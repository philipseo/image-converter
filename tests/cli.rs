use image::codecs::jpeg::JpegEncoder;
use image::{ImageDecoder, ImageEncoder, ImageReader, Rgb, RgbImage, Rgba, RgbaImage};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "image-converter-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_image-converter"))
        .args(args)
        .output()
        .unwrap()
}

fn sample_jpg(path: &Path) {
    fs::copy("tests/fixtures/sample.jpg", path).unwrap();
}

fn icc_profile(path: &Path) -> Option<Vec<u8>> {
    ImageReader::open(path)
        .unwrap()
        .into_decoder()
        .unwrap()
        .icc_profile()
        .unwrap()
}

#[test]
fn 결과_파일이_있으면_덮어쓰지_않고_건너뛴다() {
    let dir = temp_dir();
    sample_jpg(&dir.join("a.jpg"));
    fs::write(dir.join("a.webp"), b"keep").unwrap();

    let out = run(&[dir.to_str().unwrap()]);

    assert!(out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Done: 0 converted, 1 skipped, 0 failed")
    );
    assert_eq!(fs::read(dir.join("a.webp")).unwrap(), b"keep");
}

#[test]
fn 변환에_실패한_파일이_있으면_종료_코드가_1이다() {
    let dir = temp_dir();
    sample_jpg(&dir.join("a.jpg"));
    fs::write(dir.join("broken.jpg"), b"not a jpeg").unwrap();

    let out = run(&[dir.to_str().unwrap()]);

    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Done: 1 converted, 0 skipped, 1 failed")
    );
}

#[test]
fn 출력_폴더에_입력의_하위_폴더_구조를_유지한다() {
    let dir = temp_dir();
    fs::create_dir_all(dir.join("in/sub")).unwrap();
    sample_jpg(&dir.join("in/a.jpg"));
    sample_jpg(&dir.join("in/sub/b.jpg"));
    let out_dir = dir.join("out");

    let out = run(&[
        dir.join("in").to_str().unwrap(),
        "-r",
        "-o",
        out_dir.to_str().unwrap(),
    ]);

    assert!(out.status.success());
    assert!(out_dir.join("a.webp").is_file());
    assert!(out_dir.join("sub/b.webp").is_file());
}

#[test]
fn 결과_이름이_겹치는_입력은_하나만_변환한다() {
    let dir = temp_dir();
    sample_jpg(&dir.join("a.jpg"));
    RgbImage::from_pixel(4, 4, Rgb([0, 0, 255]))
        .save(dir.join("a.png"))
        .unwrap();

    let out = run(&[dir.to_str().unwrap()]);

    assert!(out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Done: 1 converted, 1 skipped, 0 failed")
    );
}

#[test]
fn 투명한_부분은_jpg에서_흰색이_된다() {
    let dir = temp_dir();
    let image = RgbaImage::from_fn(16, 16, |x, _| {
        if x < 8 {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([255, 0, 0, 255])
        }
    });
    image.save(dir.join("a.png")).unwrap();

    let out = run(&[dir.join("a.png").to_str().unwrap(), "-f", "jpg"]);

    assert!(out.status.success());
    let jpg = image::open(dir.join("a.jpg")).unwrap().to_rgb8();
    let [r, g, b] = jpg.get_pixel(2, 8).0;
    assert!(
        r > 245 && g > 245 && b > 245,
        "투명한 부분이 ({r}, {g}, {b})"
    );
}

#[test]
fn jpg의_색_프로필이_webp와_png_결과에_남는다() {
    let dir = temp_dir();
    // 이 도구는 프로필의 색 공간 서명(16~19바이트)만 보고 붙이므로 그 칸만 채운 값으로 충분하다
    let mut icc = vec![0u8; 128];
    icc[16..20].copy_from_slice(b"RGB ");
    let mut jpg = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpg, 90);
    encoder.set_icc_profile(icc.clone()).unwrap();
    encoder
        .encode_image(&RgbImage::from_pixel(8, 8, Rgb([10, 120, 200])))
        .unwrap();
    fs::write(dir.join("a.jpg"), jpg).unwrap();

    for format in ["webp", "png"] {
        let out = run(&[dir.join("a.jpg").to_str().unwrap(), "-f", format]);
        assert!(out.status.success());
        assert_eq!(
            icc_profile(&dir.join("a").with_extension(format)),
            Some(icc.clone()),
            "{format}"
        );
    }
}
