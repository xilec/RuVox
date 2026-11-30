use std::fs;

use base64::Engine as _;
use tempfile::TempDir;
use uuid::Uuid;

use crate::storage::schema::{EntrySource, ImportAssetMode, TextFormat};
use crate::storage::service::StorageService;

use super::{CommandError, image_refs, prepare_assets, read_entry_image};

const PNG: &[u8] = include_bytes!("../../tests/fixtures/images/2x2.png");

fn source_with_image() -> (TempDir, String, String) {
    let dir = TempDir::new().expect("temp dir");
    fs::create_dir(dir.path().join("maps")).expect("maps dir");
    fs::write(dir.path().join("report.md"), "# Report").expect("source file");
    fs::write(dir.path().join("maps/map.png"), PNG).expect("png");
    let source = dir.path().join("report.md").to_string_lossy().into_owned();
    let text = "# Report\n\n![Карта](maps/map.png)\n".to_string();
    (dir, source, text)
}

fn code_of(err: &CommandError) -> &str {
    match err {
        CommandError::Internal { code, .. } => code,
        other => panic!("expected Internal, got {other:?}"),
    }
}

#[test]
fn image_refs_collect_markdown_and_html_but_skip_remote() {
    let text = "![a](maps/a.png)\n<img src=\"charts/b.png\">\n![c](https://example.com/c.png)\n![d](data:image/png;base64,AA)";
    assert_eq!(image_refs(text), vec!["maps/a.png", "charts/b.png"]);
}

#[test]
fn copy_mode_stores_an_independent_snapshot() {
    let (dir, source, text) = source_with_image();
    let id = Uuid::new_v4();
    let assets = prepare_assets(dir.path(), id, &text, &source, ImportAssetMode::Copy)
        .expect("prepare assets");
    assert_eq!(assets.mode, ImportAssetMode::Copy);
    assert_eq!(assets.fallback_count, 0);

    let manifest = fs::read_to_string(
        dir.path()
            .join("sources")
            .join(id.to_string())
            .join("manifest.json"),
    )
    .expect("manifest");
    assert!(manifest.contains("maps/map.png"));
    assert!(manifest.contains("asset-0.png"));
    assert!(
        dir.path()
            .join("sources")
            .join(id.to_string())
            .join("source.md")
            .exists()
    );

    fs::write(dir.path().join("maps/map.png"), b"changed").expect("overwrite source");
    let svc = StorageService::with_cache_dir(dir.path().to_path_buf()).expect("service");
    let entry = svc
        .add_entry_with_source(
            text.clone(),
            Some(TextFormat::Markdown),
            None,
            Some(EntrySource::File),
            Some(assets),
        )
        .expect("entry");
    let uri = read_entry_image(&svc, &entry.id.to_string(), "maps/map.png").expect("image");
    let encoded = uri
        .strip_prefix("data:image/png;base64,")
        .expect("png mime");
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("base64"),
        PNG
    );
}

#[test]
fn hardlink_mode_survives_source_rename() {
    let (dir, source, text) = source_with_image();
    let id = Uuid::new_v4();
    let assets = prepare_assets(dir.path(), id, &text, &source, ImportAssetMode::Hardlink)
        .expect("prepare assets");
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            dir.path()
                .join("sources")
                .join(id.to_string())
                .join("manifest.json"),
        )
        .expect("manifest"),
    )
    .expect("valid json");
    let method = manifest["images"]["maps/map.png"]["method"]
        .as_str()
        .expect("method");
    assert_eq!(method, "hardlink");

    fs::rename(dir.path().join("maps"), dir.path().join("moved")).expect("rename source dir");
    let svc = StorageService::with_cache_dir(dir.path().to_path_buf()).expect("service");
    let entry = svc
        .add_entry_with_source(
            text,
            Some(TextFormat::Markdown),
            None,
            Some(EntrySource::File),
            Some(assets),
        )
        .expect("entry");
    assert!(read_entry_image(&svc, &entry.id.to_string(), "maps/map.png").is_ok());
}

#[test]
fn absolute_mode_rejects_traversal() {
    let (dir, source, text) = source_with_image();
    let assets = prepare_assets(
        dir.path(),
        Uuid::new_v4(),
        &text,
        &source,
        ImportAssetMode::Absolute,
    )
    .expect("prepare assets");
    assert!(assets.asset_dir.is_none());
    let svc = StorageService::with_cache_dir(dir.path().to_path_buf()).expect("service");
    let entry = svc
        .add_entry_with_source(
            text,
            Some(TextFormat::Markdown),
            None,
            Some(EntrySource::File),
            Some(assets),
        )
        .expect("entry");
    assert!(read_entry_image(&svc, &entry.id.to_string(), "maps/map.png").is_ok());
    assert!(read_entry_image(&svc, &entry.id.to_string(), "maps%2Fmap.png").is_ok());
    for url in ["../secret.png", "/etc/passwd"] {
        let err = read_entry_image(&svc, &entry.id.to_string(), url).expect_err("reject");
        assert_eq!(code_of(&err), "image.local_invalid_path", "{url}");
    }
}

#[cfg(unix)]
#[test]
fn absolute_mode_rejects_symlink_escape() {
    use std::os::unix::fs::symlink;

    let (dir, source, text) = source_with_image();
    let outside = TempDir::new().expect("outside dir");
    fs::write(outside.path().join("secret.png"), PNG).expect("outside png");
    symlink(
        outside.path().join("secret.png"),
        dir.path().join("linked.png"),
    )
    .expect("symlink");
    let assets = prepare_assets(
        dir.path(),
        Uuid::new_v4(),
        &text,
        &source,
        ImportAssetMode::Absolute,
    )
    .expect("prepare assets");
    let svc = StorageService::with_cache_dir(dir.path().to_path_buf()).expect("service");
    let entry = svc
        .add_entry_with_source(
            text,
            Some(TextFormat::Markdown),
            None,
            Some(EntrySource::File),
            Some(assets),
        )
        .expect("entry");
    let err = read_entry_image(&svc, &entry.id.to_string(), "linked.png").expect_err("reject");
    assert_eq!(code_of(&err), "image.local_invalid_path");
}

#[test]
fn entry_without_assets_has_no_image() {
    let (svc, _dir) = crate::storage::test_util::make_service();
    let entry = svc.add_entry("text".to_string()).expect("entry");
    let err = read_entry_image(&svc, &entry.id.to_string(), "a.png").expect_err("no assets");
    assert_eq!(code_of(&err), "image.local_invalid_path");
}

#[test]
fn image_refs_handle_angle_brackets_queries_and_unquoted_html_src() {
    let text = concat!(
        "![x](<maps/my map.png>)\n",
        "![y](map.png?rev=2)\n",
        "![z](map%20copy.png)\n",
        "<img src=charts/a.png>\n",
        "<img src = \"maps/spaced.png\">\n",
    );
    assert_eq!(
        image_refs(text),
        vec![
            "maps/my map.png",
            "map.png?rev=2",
            "map%20copy.png",
            "charts/a.png",
            "maps/spaced.png",
        ]
    );
}

#[test]
fn hardlink_failure_falls_back_to_a_copy_and_is_recorded() {
    let (dir, source, text) = source_with_image();
    let id = Uuid::new_v4();
    let folder = dir.path().join("sources").join(id.to_string());
    fs::create_dir_all(&folder).expect("asset folder");
    // An existing target makes hard_link fail with AlreadyExists while copy
    // still succeeds — the documented fallback path.
    fs::write(folder.join("asset-0.png"), b"old").expect("occupied target");

    let assets = prepare_assets(dir.path(), id, &text, &source, ImportAssetMode::Hardlink)
        .expect("prepare assets");
    assert_eq!(assets.fallback_count, 1);
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(folder.join("manifest.json")).expect("manifest"))
            .expect("valid json");
    assert_eq!(
        manifest["images"]["maps/map.png"]["method"].as_str(),
        Some("copy")
    );
    assert_eq!(
        manifest["images"]["maps/map.png"]["fallback"].as_bool(),
        Some(true)
    );
}

#[test]
fn html_markup_prepares_referenced_images() {
    let (dir, source, _text) = source_with_image();
    let markup = "<p>См. карту</p><img src=\"maps/map.png\">".to_string();
    let assets = prepare_assets(
        dir.path(),
        Uuid::new_v4(),
        &markup,
        &source,
        ImportAssetMode::Copy,
    )
    .expect("prepare assets");
    let folder = dir
        .path()
        .join("sources")
        .join(assets.asset_dir.expect("dir"));
    let manifest = fs::read_to_string(folder.join("manifest.json")).expect("manifest");
    assert!(manifest.contains("maps/map.png"));
}
