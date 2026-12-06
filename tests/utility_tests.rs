use std::io::Write;
use mukutistsh::error::MuktiError;
use mukutistsh::utilities::compression::{compress_path, extract_archive};
use mukutistsh::utilities::file_analyze::analyze_path;
use mukutistsh::utilities::hashing::{hash_file, sha256_file, HashAlgorithm};
use mukutistsh::utilities::image::{compress_image, inspect_image, resize_image};
use mukutistsh::utilities::json::{format_json_str, validate_json_str};
use mukutistsh::utilities::system::{collect_processes, collect_system_info};
use tempfile::TempDir;

#[test]
fn compress_and_extract_directory_round_trip() {
    let tmp = TempDir::new().unwrap();
    let src_dir = tmp.path().join("sample");
    let nested = src_dir.join("sub");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(src_dir.join("hello.txt"), b"hello mukti").unwrap();
    std::fs::write(nested.join("data.json"), br#"{"a":1}"#).unwrap();

    let zip_path = tmp.path().join("out.zip");
    let stats = compress_path(&src_dir, &zip_path).expect("compress succeeds");
    assert_eq!(stats.files_added, 2);
    assert!(zip_path.is_file());

    let dest_dir = tmp.path().join("extracted");
    let ext = extract_archive(&zip_path, &dest_dir).expect("extract succeeds");
    assert_eq!(ext.files_extracted, 2);
    assert_eq!(
        std::fs::read_to_string(dest_dir.join("hello.txt")).unwrap(),
        "hello mukti"
    );
    assert_eq!(
        std::fs::read_to_string(dest_dir.join("sub/data.json")).unwrap(),
        r#"{"a":1}"#
    );
}

#[test]
fn extract_rejects_zip_slip_path_traversal() {
    let tmp = TempDir::new().unwrap();
    let bad_zip = tmp.path().join("evil.zip");
    {
        let file = std::fs::File::create(&bad_zip).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("../escape.txt", options).unwrap();
        writer.write_all(b"pwn").unwrap();
        writer.finish().unwrap();
    }

    let dest = tmp.path().join("safe_out");
    let err = extract_archive(&bad_zip, &dest).unwrap_err();
    assert!(matches!(err, MuktiError::Utility { .. }));
    assert!(!tmp.path().join("escape.txt").exists());
}

#[test]
fn sha256_matches_known_nist_vector() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("abc.txt");
    std::fs::write(&file, b"abc").unwrap();

    let digest = sha256_file(&file).unwrap();
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn json_format_and_validate_behave_correctly() {
    validate_json_str(r#"{"k":[1,2,3]}"#).unwrap();
    assert!(validate_json_str(r#"{"bad":"#).is_err());

    let pretty = format_json_str(r#"{"b":2,"a":1}"#, false).unwrap();
    assert!(pretty.contains('\n'));

    let compact = format_json_str("{\n  \"a\": 1\n}", true).unwrap();
    assert_eq!(compact, r#"{"a":1}"#);
}

#[test]
fn system_info_reports_host_details() {
    let info = collect_system_info();
    assert!(!info.os.is_empty());
    assert!(!info.arch.is_empty());
    assert!(info.cpu_cores >= 1);
}

#[test]
fn compress_rejects_missing_input_path() {
    let tmp = TempDir::new().unwrap();
    let missing = tmp.path().join("does_not_exist.txt");
    let out = tmp.path().join("out.zip");
    let err = compress_path(&missing, &out).unwrap_err();
    assert!(matches!(err, MuktiError::Utility { .. }));
}

#[test]
fn sha512_matches_known_nist_vector() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("abc.txt");
    std::fs::write(&file, b"abc").unwrap();

    let digest = hash_file(&file, HashAlgorithm::Sha512).unwrap();
    assert_eq!(
        digest,
        "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
    );
}

#[test]
fn image_resize_compress_and_inspect_work_on_real_images() {
    let tmp = TempDir::new().unwrap();
    let src_png = tmp.path().join("src.png");

    let mut img = image::RgbaImage::new(120, 60);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([(x * 2) as u8, (y * 4) as u8, 128, 255]);
    }
    img.save(&src_png).unwrap();

    let meta = inspect_image(&src_png).unwrap();
    assert_eq!(meta.width, 120);
    assert_eq!(meta.height, 60);

    // Aspect-preserving resize when only width is specified
    let resized_png = tmp.path().join("resized.png");
    let r_meta = resize_image(&src_png, &resized_png, Some(60), None).unwrap();
    assert_eq!(r_meta.width, 60);
    assert_eq!(r_meta.height, 30);

    // Compress / transcode to JPEG with quality 75
    let out_jpg = tmp.path().join("compressed.jpg");
    let c_stats = compress_image(&src_png, &out_jpg, 75).unwrap();
    assert!(out_jpg.is_file());
    assert!(c_stats.output_bytes > 0);
}

#[test]
fn file_analyze_inspects_text_files_and_zip_archives() {
    let tmp = TempDir::new().unwrap();
    let txt = tmp.path().join("notes.txt");
    std::fs::write(&txt, "line1\nline2\nline3\n").unwrap();

    let rep = analyze_path(&txt).unwrap();
    assert_eq!(rep.size_bytes, 18);
    assert_eq!(rep.line_count, Some(3));
    assert!(!rep.is_binary);
    assert!(rep.archive_entries.is_none());

    let zip_file = tmp.path().join("notes.zip");
    compress_path(&txt, &zip_file).unwrap();
    let zip_rep = analyze_path(&zip_file).unwrap();
    assert_eq!(zip_rep.archive_entries, Some(1));
    assert_eq!(zip_rep.archive_uncompressed_bytes, Some(18));
}

#[test]
fn system_info_includes_memory_and_process_list_finds_processes() {
    let info = collect_system_info();
    assert!(info.total_memory_bytes > 0);

    let procs = collect_processes(10, None);
    assert!(!procs.is_empty());
    assert!(procs.len() <= 10);
}
