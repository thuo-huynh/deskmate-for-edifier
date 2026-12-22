//! User-facing text in English and Vietnamese: the one table. The window reads a copy of it in
//! `ui/src/strings.json`, which a test keeps current.

use deskmate_core::Language;

macro_rules! strings {
    ($($key:ident: $en:expr, $vi:expr;)*) => {
        #[allow(dead_code)] // most are read by the window, from strings.json
        pub struct Strings { $(pub $key: &'static str,)* }

        pub const EN: Strings = Strings { $($key: $en,)* };
        pub const VI: Strings = Strings { $($key: $vi,)* };

        #[cfg(test)]
        fn pairs(s: &Strings) -> Vec<(&'static str, &'static str)> { vec![$((stringify!($key), s.$key),)*] }
    };
}

strings! {
    settings: "Settings", "Cài đặt";
    back: "Back", "Quay lại";
    firmware: "Firmware", "Firmware";
    linked: "Linked", "Đã kết nối";
    searching: "Searching", "Đang tìm";
    reconnecting: "Reconnecting", "Đang kết nối lại";
    released: "Released", "Đã nhường";
    not_found: "Not found", "Không tìm thấy";
    demo: "Demo", "Dùng thử";
    preset: "Preset", "Kiểu âm";
    music: "Music", "Nhạc";
    monitor: "Monitor", "Kiểm âm";
    game: "Game", "Game";
    movie: "Movie", "Phim";
    custom: "Customized", "Tùy chỉnh";
    classic: "Classic", "Cổ điển";
    dynamic: "Dynamic", "Sống động";
    custom_m90: "Custom", "Tùy chỉnh";
    volume: "Volume", "Âm lượng";
    input: "Input Source", "Nguồn vào";
    eq: "Custom EQ", "EQ tùy chỉnh";
    reset: "Reset to flat", "Về phẳng";
    curve_name: "Name this curve", "Đặt tên đường EQ";
    save: "Save", "Lưu";
    rename: "Rename", "Đổi tên";
    delete: "Delete", "Xóa";
    cancel: "Cancel", "Hủy";
    light: "Smart Light", "Đèn thông minh";
    stays: "Stays on", "Thời gian sáng";
    always: "Always", "Luôn sáng";
    sensitivity: "Sensitivity", "Độ nhạy";
    high: "High", "Cao";
    normal: "Normal", "Vừa";
    low: "Low", "Thấp";
    release: "Release to phone", "Nhường cho điện thoại";
    take_back: "Take back", "Lấy lại loa";
    pending: "Waiting for the Speaker to confirm…", "Đang chờ loa xác nhận…";
    preset_failed: "The Preset did not change. Showing what the Speaker reports.", "Loa chưa đổi kiểu âm. Đang hiện giá trị loa báo về.";
    band_failed: "The EQ did not change. Showing what the Speaker reports.", "Loa chưa đổi EQ. Đang hiện giá trị loa báo về.";
    volume_failed: "The volume did not change. Showing what the Speaker reports.", "Loa chưa đổi âm lượng. Đang hiện giá trị loa báo về.";
    input_failed: "The Input Source did not change. Showing what the Speaker reports.", "Loa chưa đổi nguồn vào. Đang hiện giá trị loa báo về.";
    light_failed: "The Smart Light did not change. Showing what the Speaker reports.", "Loa chưa đổi đèn. Đang hiện giá trị loa báo về.";
    name_empty: "Give the curve a name.", "Hãy đặt tên cho đường EQ.";
    name_taken: "That name is already used.", "Tên này đã có rồi.";
    save_failed: "Could not save to disk.", "Không lưu được xuống đĩa.";
    hotkey_clash: "Choose two different Hotkeys.", "Hãy chọn hai phím tắt khác nhau.";
    hotkey_unavailable: "A Hotkey could not be registered. Another app may use it.", "Không đăng ký được phím tắt. Có thể app khác đang dùng.";
    dismiss: "Dismiss", "Đóng";
    search_title: "Looking for your Speaker", "Đang tìm loa của bạn";
    search_body: "This can take up to a minute.", "Có thể mất đến một phút.";
    not_found_title: "Speaker not found", "Không tìm thấy loa";
    not_found_body: "Turn the Speaker on\nPlay something to it over Bluetooth\nClose ConneX on your phone", "Bật loa\nPhát nhạc ra loa qua Bluetooth\nTắt ConneX trên điện thoại";
    retry: "Search again", "Tìm lại";
    reconnect_body: "The Speaker turned off or moved out of range. The app keeps trying.", "Loa đã tắt hoặc ra ngoài tầm. Ứng dụng vẫn đang thử.";
    released_body: "Your phone can connect now. Deskmate will not reconnect until you take the Speaker back.", "Điện thoại có thể kết nối. Deskmate không tự kết nối lại cho đến khi bạn lấy lại loa.";
    unverified: "Unverified", "Chưa kiểm chứng";
    unknown: "Unknown Speaker", "Loa chưa biết";
    unknown_body: "Deskmate shows what it can read and changes nothing.", "Deskmate chỉ hiện những gì đọc được và không thay đổi gì.";
    copy: "Copy report", "Sao chép báo cáo";
    copied: "Copied", "Đã sao chép";
    demo_body: "A pretend Speaker. Nothing is sent over Bluetooth.", "Loa giả để dùng thử. Không gửi gì qua Bluetooth.";
    language: "Language", "Ngôn ngữ";
    theme: "Theme", "Giao diện";
    system: "System", "Theo hệ thống";
    light_theme: "Light", "Sáng";
    dark_theme: "Dark", "Tối";
    startup: "Start with the system", "Khởi động cùng máy";
    hk_preset: "Cycle Preset", "Đổi kiểu âm";
    hk_input: "Cycle Input Source", "Đổi nguồn vào";
    press_keys: "Press the keys…", "Nhấn tổ hợp phím…";
    not_affiliated: "Not affiliated with Edifier.", "Không liên kết với Edifier.";
    open: "Open Deskmate", "Mở Deskmate";
    quit: "Quit", "Thoát";
}

pub fn strings(language: Language) -> &'static Strings {
    match language {
        Language::En => &EN,
        Language::Vi => &VI,
    }
}

/// Vietnamese systems get Vietnamese, everything else English.
pub fn system_language() -> Language {
    match sys_locale::get_locale() {
        Some(locale) if locale.to_ascii_lowercase().starts_with("vi") => Language::Vi,
        _ => Language::En,
    }
}

impl Strings {
    /// The translation of a Preset name from a Speaker Profile.
    pub fn preset_name<'a>(&self, name: &'a str) -> &'a str {
        match name {
            "Music" => self.music,
            "Monitor" => self.monitor,
            "Game" => self.game,
            "Movie" => self.movie,
            "Customized" => self.custom,
            "Classic" => self.classic,
            "Dynamic" => self.dynamic,
            "Custom" => self.custom_m90,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskmate_core::{M60, M90};
    use std::collections::BTreeMap;

    #[test]
    fn every_string_has_both_languages() {
        for (key, text) in pairs(&EN).into_iter().chain(pairs(&VI)) {
            assert!(!text.trim().is_empty(), "{key} is empty");
        }
    }

    #[test]
    fn every_preset_has_a_translation() {
        for (_, name) in M60.presets.iter().chain(M90.presets) {
            assert!(pairs(&EN).iter().any(|(_, text)| text == name), "{name}");
        }
    }

    /// `UPDATE_STRINGS=1 cargo test -p deskmate` rewrites the file.
    #[test]
    fn strings_json_is_current() {
        let table: BTreeMap<&str, BTreeMap<_, _>> = [("en", &EN), ("vi", &VI)]
            .map(|(code, s)| (code, pairs(s).into_iter().collect()))
            .into_iter()
            .collect();
        let want = serde_json::to_string_pretty(&table).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/src/strings.json");
        if std::env::var_os("UPDATE_STRINGS").is_some() {
            std::fs::write(path, &want).unwrap();
        }
        let have = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            have.replace('\r', "") == want,
            "strings.json is out of date"
        );
    }
}
