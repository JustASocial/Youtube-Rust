use std::sync::OnceLock;
#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}
pub fn language() -> &'static str {
    static LANG: OnceLock<&str> = OnceLock::new();
    LANG.get_or_init(|| {
        // Explicit per-launch override for testing without changing Windows.
        if let Some(tag) =
            std::env::args_os().find_map(|s| s.to_str()?.strip_prefix("--lang=").map(str::to_owned))
        {
            return if tag
                .split(['-', '_'])
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("ru"))
            {
                "ru"
            } else {
                "en"
            };
        }
        let lang = unsafe { GetUserDefaultUILanguage() };
        if lang & 0x3ff == 0x19 {
            "ru"
        } else {
            "en"
        }
    })
}
pub fn choose<'a>(ru: &'a str, en: &'a str) -> &'a str {
    if language() == "ru" {
        ru
    } else {
        en
    }
}
pub fn message(text: &str) -> String {
    if language() == "ru" {
        return text.to_owned();
    }
    let mut result = text.to_owned();
    for line in include_str!("native.tsv").lines() {
        if let Some((ru, en)) = line.split_once('|') {
            if result.contains(ru) {
                result = result.replace(ru, en);
            }
        }
    }
    result
}
