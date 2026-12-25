//! freshGram outgoing-media privacy: strip EXIF/container metadata before upload and
//! optionally replace the user's filename with a random one.
//!
//! Port origin: `freshGram` `Telegram/SourceFiles/ayu/utils/strip_metadata.cpp`.
//! Images (JPEG, PNG, WebP) and ISO BMFF videos (MP4/MOV) are rewritten losslessly without
//! decoding the pixels, so image quality, animation and existing orientation are preserved.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tg_core::MetadataSettings;

use super::OutgoingMedia;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const JPEG_EXIF_HEADER: &[u8] = b"Exif\0\0";
const MAX_BOX_DEPTH: usize = 8;

/// Applies the freshGram metadata policy to an outgoing media payload in place.
pub(super) fn sanitize_outgoing_media(media: &mut OutgoingMedia, settings: MetadataSettings) {
    if !settings.strip_metadata && !settings.randomize_filenames {
        return;
    }

    match media {
        OutgoingMedia::Photo {
            bytes, file_name, ..
        } => {
            if settings.strip_metadata {
                strip_image_in_place(bytes);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "jpg");
            }
        }
        OutgoingMedia::Document {
            bytes,
            file_name,
            mime_type,
            thumb_bytes,
            ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, mime_type);
                strip_optional_image(thumb_bytes);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "bin");
            }
        }
        OutgoingMedia::Video {
            bytes,
            file_name,
            mime_type,
            thumb_bytes,
            video_cover_bytes,
            ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, mime_type);
                strip_optional_image(thumb_bytes);
                strip_optional_image(video_cover_bytes);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "mp4");
            }
        }
        OutgoingMedia::Voice {
            bytes, file_name, ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, "audio/ogg");
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "ogg");
            }
        }
        OutgoingMedia::Audio {
            bytes,
            file_name,
            mime_type,
            thumb_bytes,
            ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, mime_type);
                strip_optional_image(thumb_bytes);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "mp3");
            }
        }
        OutgoingMedia::Sticker {
            bytes,
            file_name,
            mime_type,
            ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, mime_type);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "webp");
            }
        }
        OutgoingMedia::Gif {
            bytes,
            file_name,
            mime_type,
            thumb_bytes,
            ..
        } => {
            if settings.strip_metadata {
                strip_media_in_place(bytes, file_name, mime_type);
                strip_optional_image(thumb_bytes);
            }
            if settings.randomize_filenames {
                *file_name = randomized_name(file_name, "mp4");
            }
        }
        OutgoingMedia::Location(_) | OutgoingMedia::Contact(_) => {}
    }
}

fn strip_optional_image(thumb: &mut Option<Vec<u8>>) {
    if let Some(bytes) = thumb.as_mut() {
        strip_image_in_place(bytes);
    }
}

fn strip_image_in_place(bytes: &mut Vec<u8>) {
    if let Some(stripped) = strip_image_metadata(bytes) {
        *bytes = stripped;
    }
}

fn strip_media_in_place(bytes: &mut Vec<u8>, file_name: &str, mime_type: &str) {
    if bytes.is_empty() {
        return;
    }
    if let Some(stripped) = strip_image_metadata(bytes) {
        *bytes = stripped;
        return;
    }
    if looks_like_video(bytes, file_name, mime_type)
        && let Some(stripped) = strip_video_metadata(bytes)
    {
        *bytes = stripped;
    }
}

fn looks_like_video(bytes: &[u8], file_name: &str, mime_type: &str) -> bool {
    if bytes.get(4..8) == Some(&b"ftyp"[..]) {
        return true;
    }
    if mime_type.eq_ignore_ascii_case("video/mp4")
        || mime_type.eq_ignore_ascii_case("video/quicktime")
    {
        return true;
    }
    safe_extension(file_name).is_some_and(|ext| {
        ext.eq_ignore_ascii_case("mp4")
            || ext.eq_ignore_ascii_case("mov")
            || ext.eq_ignore_ascii_case("m4v")
    })
}

/// Returns a replacement file name with the original extension (when safe) and a random base.
fn randomized_name(original: &str, default_ext: &str) -> String {
    let ext = safe_extension(original).unwrap_or(default_ext);
    if ext.is_empty() {
        format!("tg_{:016x}", random_token())
    } else {
        format!("tg_{:016x}.{ext}", random_token())
    }
}

fn safe_extension(name: &str) -> Option<&str> {
    let (_, ext) = name.rsplit_once('.')?;
    if ext.is_empty() || ext.len() > 10 || !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(ext)
}

static RANDOM_COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn random_token() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let sequence = RANDOM_COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mut value = nanos ^ sequence ^ (u64::from(std::process::id()) << 32);
    // SplitMix64 finalizer: cheap, dependency-free and enough to avoid guessing from a clock.
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

// ============================================================================
// Images
// ============================================================================

fn strip_image_metadata(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > 12 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        strip_jpeg(bytes)
    } else if bytes.starts_with(PNG_SIGNATURE) {
        strip_png(bytes)
    } else if bytes.len() > 12
        && bytes.starts_with(b"RIFF")
        && bytes.get(8..12) == Some(&b"WEBP"[..])
    {
        strip_webp(bytes)
    } else {
        None
    }
}

fn read_be16(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_be32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_le32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn orientation_of_tiff(tiff: &[u8]) -> u8 {
    if tiff.len() < 8 {
        return 1;
    }
    let little = match (tiff[0], tiff[1]) {
        (b'I', b'I') => true,
        (b'M', b'M') => false,
        _ => return 1,
    };
    let read16 = |at: usize| -> Option<u32> {
        let pair = tiff.get(at..at + 2)?;
        Some(u32::from(if little {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        }))
    };
    let read32 = |at: usize| -> Option<u32> {
        let quad = tiff.get(at..at + 4)?;
        Some(if little {
            u32::from_le_bytes([quad[0], quad[1], quad[2], quad[3]])
        } else {
            u32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]])
        })
    };
    let Some(ifd) = read32(4).map(|v| v as usize) else {
        return 1;
    };
    if ifd < 8 || ifd + 2 > tiff.len() {
        return 1;
    }
    let count = read16(ifd).unwrap_or(0) as usize;
    for index in 0..count {
        let entry = ifd + 2 + index * 12;
        if entry + 12 > tiff.len() {
            break;
        }
        if read16(entry) == Some(0x0112) && read16(entry + 2) == Some(3) {
            let value = read16(entry + 8).unwrap_or(1);
            if (1..=8).contains(&value) {
                return value as u8;
            }
            return 1;
        }
    }
    1
}

/// Minimal big-endian TIFF header containing only the EXIF orientation tag.
fn orientation_tiff(orientation: u8) -> Vec<u8> {
    let mut tiff = Vec::with_capacity(26);
    tiff.extend_from_slice(b"MM");
    tiff.extend_from_slice(&42u16.to_be_bytes());
    tiff.extend_from_slice(&8u32.to_be_bytes());
    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend_from_slice(&0x0112u16.to_be_bytes());
    tiff.extend_from_slice(&3u16.to_be_bytes());
    tiff.extend_from_slice(&1u32.to_be_bytes());
    tiff.extend_from_slice(&u16::from(orientation).to_be_bytes());
    tiff.extend_from_slice(&0u16.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());
    tiff
}

fn append_jpeg_orientation(out: &mut Vec<u8>, orientation: u8) {
    let tiff = orientation_tiff(orientation);
    let length = 2 + JPEG_EXIF_HEADER.len() + tiff.len();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&(length as u16).to_be_bytes());
    out.extend_from_slice(JPEG_EXIF_HEADER);
    out.extend_from_slice(&tiff);
}

fn strip_jpeg(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 4 || input[0] != 0xFF || input[1] != 0xD8 {
        return None;
    }
    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut orientation: u8 = 1;
    let mut orientation_written = false;
    let mut at = 2usize;
    while at + 2 <= input.len() {
        if input[at] != 0xFF {
            return None;
        }
        let marker = input[at + 1];
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0xD9 {
            if orientation >= 2 && !orientation_written {
                append_jpeg_orientation(&mut out, orientation);
            }
            out.extend_from_slice(&[0xFF, 0xD9]);
            return Some(out);
        }
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            out.extend_from_slice(&input[at..at + 2]);
            at += 2;
            continue;
        }
        if marker == 0x00 {
            return None;
        }
        if at + 4 > input.len() {
            return None;
        }
        let length = read_be16(input, at + 2)? as usize;
        if length < 2 || at + 2 + length > input.len() {
            return None;
        }
        let payload = &input[at + 4..at + 2 + length];
        let mut keep = true;
        if marker == 0xE0 {
            keep = payload.starts_with(b"JFIF\0");
        } else if marker == 0xE1 {
            keep = false;
            if payload.starts_with(JPEG_EXIF_HEADER) {
                orientation = orientation_of_tiff(&payload[JPEG_EXIF_HEADER.len()..]);
            }
        } else if marker == 0xE2 {
            keep = payload.starts_with(b"ICC_PROFILE\0");
        } else if marker == 0xEE {
            keep = payload.starts_with(b"Adobe");
        } else if marker == 0xFE || (0xE3..=0xEF).contains(&marker) {
            keep = false;
        }
        if marker != 0xE0 && marker != 0xE1 && orientation >= 2 && !orientation_written {
            append_jpeg_orientation(&mut out, orientation);
            orientation_written = true;
        }
        if keep {
            out.extend_from_slice(&input[at..at + 2 + length]);
        }
        at += 2 + length;
        if marker == 0xDA {
            while at + 1 < input.len() {
                if input[at] == 0xFF
                    && input[at + 1] != 0x00
                    && !(0xD0..=0xD7).contains(&input[at + 1])
                    && input[at + 1] != 0xFF
                {
                    break;
                }
                out.push(input[at]);
                at += 1;
            }
        }
    }
    None
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn append_png_exif(out: &mut Vec<u8>, orientation: u8) {
    let tiff = orientation_tiff(orientation);
    out.extend_from_slice(&(tiff.len() as u32).to_be_bytes());
    let type_start = out.len();
    out.extend_from_slice(b"eXIf");
    out.extend_from_slice(&tiff);
    let checksum = crc32(&out[type_start..]);
    out.extend_from_slice(&checksum.to_be_bytes());
}

fn strip_png(input: &[u8]) -> Option<Vec<u8>> {
    if !input.starts_with(PNG_SIGNATURE) {
        return None;
    }
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut orientation: u8 = 1;
    let mut at = PNG_SIGNATURE.len();
    while at + 12 <= input.len() {
        let length = read_be32(input, at)? as usize;
        let data_start = at + 8;
        let data_end = data_start.checked_add(length)?;
        let chunk_end = data_end.checked_add(4)?;
        if chunk_end > input.len() {
            return None;
        }
        let chunk_type = &input[at + 4..at + 8];
        let data = &input[data_start..data_end];
        let keep = !(chunk_type == b"tEXt".as_slice()
            || chunk_type == b"zTXt".as_slice()
            || chunk_type == b"iTXt".as_slice()
            || chunk_type == b"eXIf".as_slice()
            || chunk_type == b"tIME".as_slice());
        if chunk_type == b"eXIf".as_slice() {
            orientation = orientation_of_tiff(data);
        }
        if keep {
            if chunk_type == b"IHDR".as_slice() {
                header.extend_from_slice(&input[at..chunk_end]);
            } else {
                body.extend_from_slice(&input[at..chunk_end]);
            }
        }
        if chunk_type == b"IEND".as_slice() {
            if header.is_empty() {
                return None;
            }
            let mut out = Vec::with_capacity(input.len());
            out.extend_from_slice(PNG_SIGNATURE);
            out.extend_from_slice(&header);
            if orientation >= 2 {
                append_png_exif(&mut out, orientation);
            }
            out.extend_from_slice(&body);
            return Some(out);
        }
        at = chunk_end;
    }
    None
}

fn strip_webp(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 20 || !input.starts_with(b"RIFF") || input.get(8..12) != Some(&b"WEBP"[..]) {
        return None;
    }
    let mut chunks = Vec::with_capacity(input.len());
    let mut orientation: u8 = 1;
    let mut extended = false;
    let mut at = 12usize;
    while at + 8 <= input.len() {
        let fourcc = &input[at..at + 4];
        let length = read_le32(input, at + 4)? as usize;
        let padded = length + (length & 1);
        if at + 8 + length > input.len() {
            return None;
        }
        let whole_end = (at + 8 + padded).min(input.len());
        if fourcc == b"EXIF" {
            let payload = &input[at + 8..at + 8 + length];
            let skip = if payload.starts_with(JPEG_EXIF_HEADER) {
                JPEG_EXIF_HEADER.len()
            } else {
                0
            };
            orientation = orientation_of_tiff(&payload[skip..]);
        } else if fourcc == b"VP8X" && length >= 10 {
            extended = true;
            let mut whole = input[at..whole_end].to_vec();
            if whole.len() > 8 {
                whole[8] &= !0x0C;
            }
            chunks.extend_from_slice(&whole);
        } else if fourcc != b"XMP " {
            chunks.extend_from_slice(&input[at..whole_end]);
        }
        at += 8 + padded;
    }
    if !extended {
        return Some(input.to_vec());
    }
    if orientation >= 2 {
        let tiff = orientation_tiff(orientation);
        chunks.extend_from_slice(b"EXIF");
        chunks.extend_from_slice(&(tiff.len() as u32).to_le_bytes());
        chunks.extend_from_slice(&tiff);
        if tiff.len() % 2 == 1 {
            chunks.push(0);
        }
        if let Some(position) = chunks.windows(4).position(|window| window == b"VP8X")
            && position + 9 <= chunks.len()
        {
            chunks[position + 8] |= 0x08;
        }
    }
    let mut out = Vec::with_capacity(12 + chunks.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(4u32.saturating_add(chunks.len() as u32)).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&chunks);
    Some(out)
}

// ============================================================================
// ISO BMFF video (MP4 / MOV)
// ============================================================================

struct BoxHeader {
    start: usize,
    size: usize,
    header: usize,
    kind: [u8; 4],
}

fn read_box(data: &[u8], at: usize, end: usize) -> Option<BoxHeader> {
    if at.checked_add(8)? > end {
        return None;
    }
    let size32 = read_be32(data, at)?;
    let kind: [u8; 4] = data.get(at + 4..at + 8)?.try_into().ok()?;
    let (header, size) = if size32 == 0 {
        (8usize, end.checked_sub(at)? as u64)
    } else if size32 == 1 {
        if at.checked_add(16)? > end {
            return None;
        }
        let bytes: [u8; 8] = data.get(at + 8..at + 16)?.try_into().ok()?;
        (16usize, u64::from_be_bytes(bytes))
    } else {
        (8usize, u64::from(size32))
    };
    let size = usize::try_from(size).ok()?;
    if size < header || size > end - at {
        return None;
    }
    Some(BoxHeader {
        start: at,
        size,
        header,
        kind,
    })
}

fn blank_box(data: &mut [u8], header: &BoxHeader) {
    data[header.start + 4..header.start + 8].copy_from_slice(b"free");
    let payload_start = header.start + header.header;
    let payload_end = header.start + header.size;
    data[payload_start..payload_end].fill(0);
}

fn zero_box_times(data: &mut [u8], header: &BoxHeader) {
    let payload_start = header.start + header.header;
    if payload_start >= header.start + header.size || payload_start >= data.len() {
        return;
    }
    let version = data[payload_start];
    let width = if version == 1 { 8 } else { 4 };
    let from = payload_start + 4;
    let to = from + 2 * width;
    if to > header.start + header.size || to > data.len() {
        return;
    }
    data[from..to].fill(0);
}

fn walk_mp4_boxes(
    data: &mut [u8],
    begin: usize,
    end: usize,
    depth: usize,
    found_moov: &mut bool,
) -> bool {
    if depth > MAX_BOX_DEPTH {
        return false;
    }
    let mut at = begin;
    while at + 8 <= end {
        let Some(header) = read_box(data, at, end) else {
            return false;
        };
        let next = header.start + header.size;
        let inner = header.start + header.header;
        if header.kind == *b"udta" || header.kind == *b"meta" || header.kind == *b"XMP_" {
            blank_box(data, &header);
        } else if depth == 0 && header.kind == *b"uuid" {
            blank_box(data, &header);
        } else if header.kind == *b"mvhd" || header.kind == *b"tkhd" || header.kind == *b"mdhd" {
            zero_box_times(data, &header);
        } else if header.kind == *b"moov" {
            *found_moov = true;
            if !walk_mp4_boxes(data, inner, next, depth + 1, found_moov) {
                return false;
            }
        } else if depth > 0
            && (header.kind == *b"trak" || header.kind == *b"mdia")
            && !walk_mp4_boxes(data, inner, next, depth + 1, found_moov)
        {
            return false;
        }
        at = next;
    }
    true
}

fn strip_video_metadata(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 8 {
        return None;
    }
    let mut out = input.to_vec();
    let mut found_moov = false;
    let end = out.len();
    if !walk_mp4_boxes(&mut out, 0, end, 0, &mut found_moov) || !found_moov {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_bytes(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    fn jpeg_with_metadata() -> Vec<u8> {
        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]);
        // APP0 JFIF is kept.
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
        jpeg.extend_from_slice(b"JFIF\0");
        jpeg.extend_from_slice(&[0u8; 8]);
        // APP1 EXIF with orientation 6 (rotated) must be replaced by a bare orientation tag.
        let exif_payload =
            b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        jpeg.extend_from_slice(&((2 + exif_payload.len()) as u16).to_be_bytes());
        jpeg.extend_from_slice(exif_payload);
        // COM comment contains identifying text and must be dropped.
        jpeg.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x07]);
        jpeg.extend_from_slice(b"secret");
        // Minimal SOS header, entropy data and EOI.
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 1, 2, 3, 4, 5, 6]);
        jpeg.extend_from_slice(&[0x12, 0x34]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    #[test]
    fn jpeg_strips_comments_and_keeps_orientation() {
        let input = jpeg_with_metadata();
        let output = strip_image_metadata(&input).expect("jpeg");
        assert!(output.starts_with(&[0xFF, 0xD8]));
        assert!(output.ends_with(&[0xFF, 0xD9]));
        assert!(has_bytes(&output, b"JFIF\0"));
        assert!(!has_bytes(&output, b"secret"));
        let app1_count = output
            .windows(2)
            .filter(|window| *window == b"\xFF\xE1".as_slice())
            .count();
        assert_eq!(app1_count, 1, "only the bare orientation EXIF remains");
        let exif_at = output
            .windows(6)
            .position(|w| w == JPEG_EXIF_HEADER)
            .expect("exif");
        assert_eq!(orientation_of_tiff(&output[exif_at + 6..]), 6);
    }

    #[test]
    fn png_removes_text_chunks_and_preserves_pixels() {
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0u8; 13]);
        png.extend_from_slice(&[0u8; 4]);
        png.extend_from_slice(&10u32.to_be_bytes());
        png.extend_from_slice(b"tEXt");
        png.extend_from_slice(b"secretdata");
        png.extend_from_slice(&[0u8; 4]);
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&[9, 8, 7, 6]);
        png.extend_from_slice(&[0u8; 4]);
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0u8; 4]);

        let output = strip_image_metadata(&png).expect("png");
        assert!(output.starts_with(PNG_SIGNATURE));
        assert!(!has_bytes(&output, b"secretdata"));
        assert!(has_bytes(&output, b"IDAT"));
        assert!(output.ends_with(b"\0\0\0\0IEND\0\0\0\0"));
    }

    #[test]
    fn webp_removes_exif_and_xmp_and_clears_flags() {
        let mut webp = Vec::new();
        webp.extend_from_slice(b"RIFF");
        webp.extend_from_slice(&0u32.to_le_bytes());
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(b"VP8X");
        webp.extend_from_slice(&10u32.to_le_bytes());
        webp.push(0x0C);
        webp.extend_from_slice(&[0u8; 9]);
        webp.extend_from_slice(b"EXIF");
        webp.extend_from_slice(&12u32.to_le_bytes());
        webp.extend_from_slice(b"Exif\0\0SECRET");
        webp.extend_from_slice(b"XMP ");
        webp.extend_from_slice(&5u32.to_le_bytes());
        webp.extend_from_slice(b"xmp!!");
        webp.push(0);
        webp.extend_from_slice(b"VP8 ");
        webp.extend_from_slice(&4u32.to_le_bytes());
        webp.extend_from_slice(&[1, 2, 3, 4]);

        let output = strip_image_metadata(&webp).expect("webp");
        assert!(output.starts_with(b"RIFF"));
        assert!(!has_bytes(&output, b"SECRET"));
        assert!(!has_bytes(&output, b"xmp!!"));
        assert!(!has_bytes(&output, b"XMP "));
        assert_eq!(output[20] & 0x0C, 0, "EXIF and XMP flags are cleared");
        assert!(has_bytes(&output, b"VP8 "));
    }

    fn mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    fn mp4_with_metadata() -> Vec<u8> {
        let mut mvhd_payload = vec![0u8; 20];
        mvhd_payload[0] = 0; // version 0: creation and modification are 32-bit.
        mvhd_payload[4..8].copy_from_slice(&111u32.to_be_bytes());
        mvhd_payload[8..12].copy_from_slice(&222u32.to_be_bytes());
        let mvhd = mp4_box(b"mvhd", &mvhd_payload);
        let meta = mp4_box(b"meta", b"secretgps");
        let udta = mp4_box(b"udta", &meta);
        let mut moov_payload = Vec::new();
        moov_payload.extend_from_slice(&mvhd);
        moov_payload.extend_from_slice(&udta);
        let moov = mp4_box(b"moov", &moov_payload);
        let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
        let mdat = mp4_box(b"mdat", b"MEDIA");

        let mut file = Vec::new();
        file.extend_from_slice(&ftyp);
        file.extend_from_slice(&moov);
        file.extend_from_slice(&mdat);
        file
    }

    #[test]
    fn mp4_blanks_metadata_boxes_and_timestamps() {
        let input = mp4_with_metadata();
        let output = strip_video_metadata(&input).expect("mp4");
        assert_eq!(output.len(), input.len());
        assert!(has_bytes(&output, b"MEDIA"));
        assert!(!has_bytes(&output, b"secret"));
        assert!(!has_bytes(&output, b"udta"));
        assert!(!has_bytes(&output, b"meta"));
        assert!(
            output
                .windows(4)
                .filter(|w| *w == b"free".as_slice())
                .count()
                >= 2
        );
        let mvhd_at = find_bytes(&output, b"mvhd").expect("mvhd");
        // Bytes before 'mvhd': 4 bytes size; after: 8-byte box header, version/flags, two times.
        let payload = mvhd_at + 4;
        assert!(
            output[payload + 4..payload + 12]
                .iter()
                .all(|byte| *byte == 0)
        );
    }

    #[test]
    fn mp4_without_moov_is_left_alone() {
        assert!(strip_video_metadata(b"not-an-mp4").is_none());
    }

    #[test]
    fn randomization_replaces_original_name_and_keeps_extension() {
        let first = randomized_name("private-photo.JPG", "jpg");
        let second = randomized_name("private-photo.JPG", "jpg");
        assert!(first.starts_with("tg_"));
        assert!(first.ends_with(".JPG"));
        assert!(!first.contains("private"));
        assert_ne!(first, second);
        assert!(randomized_name("", "mp4").ends_with(".mp4"));
        assert!(!randomized_name("bad.extension with spaces", "bin").contains(' '));
    }

    #[test]
    fn sanitize_outgoing_document_applies_both_policies() {
        let mut media = OutgoingMedia::Document {
            bytes: jpeg_with_metadata(),
            file_name: "private.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            thumb_bytes: Some(jpeg_with_metadata()),
            force_file: false,
            spoiler: false,
        };
        sanitize_outgoing_media(
            &mut media,
            MetadataSettings {
                strip_metadata: true,
                randomize_filenames: true,
            },
        );
        let OutgoingMedia::Document {
            bytes,
            file_name,
            thumb_bytes,
            ..
        } = &media
        else {
            panic!("document variant changed");
        };
        assert!(!has_bytes(bytes, b"secret"));
        assert!(!has_bytes(thumb_bytes.as_ref().expect("thumb"), b"secret"));
        assert!(file_name.starts_with("tg_") && file_name.ends_with(".jpg"));
    }
}
