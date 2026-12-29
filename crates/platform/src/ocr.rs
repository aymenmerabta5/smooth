//! The words in a picture, read on this computer by the OCR Windows ships. Nothing leaves the
//! machine, and where no language pack for it is installed there simply is no text.
use crate::image::Pixels;
use windows::core::*;
use windows::Graphics::Imaging::BitmapPixelFormat;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{Buffer, IBuffer};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::IBufferByteAccess;

fn apartment() {
    thread_local! {
        static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    READY.with(|r| {
        if !r.get() {
            r.set(true);
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
        }
    });
}

/// Premultiplied BGRA (ours) to the straight BGRA the bitmap wants.
fn straight(p: &Pixels) -> Vec<u8> {
    p.bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|px| {
            let [b, g, r, a] = *px;
            if a == 0 || a == 255 {
                [b, g, r, a]
            } else {
                let scale = |c: u8| ((c as u32 * 255) / a as u32).min(255) as u8;
                [scale(b), scale(g), scale(r), a]
            }
        })
        .collect()
}

/// The text in this picture, line by line, or `None` where Windows cannot read it.
pub fn recognize(p: &Pixels) -> Option<String> {
    if p.w == 0 || p.h == 0 || p.bgra.len() < (p.w * p.h * 4) as usize {
        return None;
    }
    apartment();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let bytes = straight(p);
    let created = Buffer::Create(bytes.len() as u32).ok()?;
    let buffer: IBuffer = created.cast().ok()?;
    {
        let access: IBufferByteAccess = buffer.cast().ok()?;
        let ptr = unsafe { access.Buffer().ok()? };
        if ptr.is_null() {
            return None;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        }
    }
    buffer.SetLength(bytes.len() as u32).ok()?;
    let bitmap = windows::Graphics::Imaging::SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32).ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.join().ok()?;
    let text = result.Text().ok()?.to_string();
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads letters from a picture made on this machine, with its OCR language packs"]
    fn reads_what_is_in_the_picture() {
        // A known picture: a file whose name is the words in it, drawn by hand here as blocks is
        // not text; instead this test runs only where the caller points it at a real picture:
        // set SMOOTH_OCR_IMAGE to a PNG with text and SMOOTH_OCR_TEXT to a word in it.
        let Ok(path) = std::env::var("SMOOTH_OCR_IMAGE") else {
            eprintln!("skip: SMOOTH_OCR_IMAGE not set");
            return;
        };
        let want = std::env::var("SMOOTH_OCR_TEXT").unwrap_or_default();
        apartment();
        let p = crate::image::load(&path, 2000).expect("the picture loads");
        let text = recognize(&p).expect("the picture has text");
        println!("read: {text:?}");
        assert!(want.is_empty() || text.to_lowercase().contains(&want.to_lowercase()), "no {want:?} in {text:?}");
    }
}
