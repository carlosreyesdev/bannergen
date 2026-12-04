use std::path::PathBuf;

pub const NOTO_SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
pub const NOTO_SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/NotoSans-Bold.ttf");
pub const FIRA_CODE_REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraCode-Regular.ttf");

pub fn build_usvg_fontdb(extra_font_files: &[PathBuf]) -> resvg::usvg::fontdb::Database {
    let mut db = resvg::usvg::fontdb::Database::new();
    db.load_font_data(NOTO_SANS_REGULAR.to_vec());
    db.load_font_data(NOTO_SANS_BOLD.to_vec());
    db.load_font_data(FIRA_CODE_REGULAR.to_vec());

    for path in extra_font_files {
        if path.exists() {
            let _ = db.load_font_file(path);
        }
    }

    db.load_system_fonts();
    db.set_sans_serif_family("Noto Sans");
    db.set_monospace_family("Fira Code");
    db
}

pub fn build_cosmic_font_system(extra_font_files: &[PathBuf]) -> cosmic_text::FontSystem {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(NOTO_SANS_REGULAR.to_vec());
    db.load_font_data(NOTO_SANS_BOLD.to_vec());
    db.load_font_data(FIRA_CODE_REGULAR.to_vec());

    for path in extra_font_files {
        if path.exists() {
            let _ = db.load_font_file(path);
        }
    }

    db.load_system_fonts();
    db.set_sans_serif_family("Noto Sans");
    db.set_monospace_family("Fira Code");
    cosmic_text::FontSystem::new_with_locale_and_db("en-US".to_string(), db)
}
