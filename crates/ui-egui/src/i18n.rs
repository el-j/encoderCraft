//! Interface translations through craft-i18n. Strings in code stay English and are the lookup keys; the catalogs map
//! them to display text where they are drawn. Command ids, menu command parameters, preference values, the CLI, MCP and
//! automation never see translated text. A string without a translation shows in English, so coverage grows in steps
//! and a missing translation never fails a build, a test or a release.
//!
//! The catalogs live in [storytold/craft-i18n](https://github.com/storytold/craft-i18n) (`locales/<code>/common.tsv`,
//! shared by the Craft apps, and `encodercraft.tsv`), not in this repository. `build.rs` embeds them from
//! `CRAFT_I18N_DIR`; without it the build is English only. Lookup, fallback (encoderCraft's rows over shared ones),
//! language names and the system language are the `craft-i18n` crate's. A feature PR here adds the English only;
//! translations are added in craft-i18n (AGENTS.md).
//!
//! - [`tl!`] / [`t`]: a UI string in the language the interface is drawn in ([`set_current`]).
//! - [`tid`]: a command's label, keyed by its command id with the English label as fallback.

use std::cell::Cell;
use std::sync::{Arc, LazyLock};

use craft_i18n::{Direction, I18n, Lang};

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The `language` preference value that follows the operating system's language.
pub const SYSTEM: &str = "auto";

/// The embedded catalogs. English and every embedded language whose script is supported on the
/// current target are offered. On WASM, system fonts are unavailable, so right-to-left catalogs
/// are only offered when an embedded face covers their script. A locale is parsed on its first
/// lookup.
static I18N: LazyLock<Arc<I18n>> = LazyLock::new(|| {
    let offered =
        offered_codes(cfg!(target_arch = "wasm32"), CRAFT_I18N, |script| crate::fonts::CRAFT_FONTS.iter().any(|face| face.has_script(script)));
    let (i18n, problems) = I18n::new(CRAFT_I18N, &offered);
    for problem in problems {
        log::warn!("interface catalogs: {problem}");
    }
    Arc::new(i18n)
});

/// Language codes offered for `entries`: English first, skipping RTL catalogs on WASM unless
/// `has_script` confirms every required script is embedded.
fn offered_codes<'a>(wasm: bool, entries: &[(&'a str, &'a str, &'a str)], has_script: impl Fn(&str) -> bool) -> Vec<&'a str> {
    let mut offered = vec!["en"];
    for &(code, ..) in entries {
        if wasm && craft_i18n::direction(code) == Direction::Rtl && !craft_i18n::scripts(code).iter().all(|script| has_script(script.code())) {
            continue;
        }
        offered.push(code);
    }
    offered
}

thread_local! {
    /// The language the interface is drawn in. Per thread, so a test that switches it leaves other tests alone.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::EN) };
}

/// Translate a UI string into the language the interface is drawn in.
macro_rules! tl {
    ($s:expr) => {
        $crate::i18n::t($s)
    };
}
pub(crate) use tl;

/// Map legacy ISO 639-1 primary language subtags (`iw` → `he`, `ji` → `yi`, `in` → `id`)
/// to their canonical equivalents while preserving script and region subtags.
pub fn normalize_legacy_tag(tag: &str) -> String {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let base = trimmed.split(['.', '@']).next().unwrap_or(trimmed).replace('_', "-");
    let mut parts = base.split('-').filter(|p| !p.is_empty());
    let Some(first) = parts.next() else {
        return String::new();
    };
    let mapped = match first.to_ascii_lowercase().as_str() {
        "iw" => "he",
        "ji" => "yi",
        "in" => "id",
        _ => first,
    };
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() { mapped.to_owned() } else { format!("{mapped}-{}", rest.join("-")) }
}

fn match_tag_with_legacy(i18n: &I18n, raw: &str) -> Option<Lang> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(lang) = i18n.match_tag(trimmed) {
        return Some(lang);
    }
    let normalized = normalize_legacy_tag(trimmed);
    (!normalized.is_empty()).then(|| i18n.match_tag(&normalized)).flatten()
}

#[cfg(any(test, all(unix, not(any(target_vendor = "apple", target_os = "android")))))]
fn resolve_posix_env(i18n: &I18n, env: &impl Fn(&str) -> Option<String>) -> Option<Lang> {
    let mut tags: Vec<String> = env("LANGUAGE").map(|val| val.split(':').map(str::to_owned).collect()).unwrap_or_default();
    tags.extend(["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().filter_map(env));
    tags.into_iter().find_map(|tag| match_tag_with_legacy(i18n, &tag))
}

fn resolve_system_with(i18n: &I18n, env: &impl Fn(&str) -> Option<String>) -> Lang {
    #[cfg(any(test, all(unix, not(any(target_vendor = "apple", target_os = "android")))))]
    if let Some(lang) = resolve_posix_env(i18n, env) {
        return lang;
    }
    #[cfg(not(any(test, all(unix, not(any(target_vendor = "apple", target_os = "android"))))))]
    let _ = env;
    i18n.system_lang()
}

fn resolve_with(i18n: &I18n, preference: &str, env: &impl Fn(&str) -> Option<String>) -> Lang {
    let trimmed = preference.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(SYSTEM) {
        return resolve_system_with(i18n, env);
    }
    i18n.from_code(trimmed).or_else(|| match_tag_with_legacy(i18n, trimmed)).unwrap_or_else(|| resolve_system_with(i18n, env))
}

/// The language the `language` preference asks for: [`SYSTEM`], or a code this build doesn't offer, follows the
/// operating system's language (English when the system's isn't offered).
pub fn resolve(preference: &str) -> Lang {
    resolve_with(&I18N, preference, &|key| std::env::var(key).ok())
}

/// Whether `tag` names a right-to-left locale (ignoring BCP 47 `x-*` private-use tags).
pub fn is_rtl_code(tag: &str) -> bool {
    let trimmed = tag.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.is_empty() || lower.starts_with("x-") {
        return false;
    }
    let normalized = normalize_legacy_tag(trimmed);
    craft_i18n::direction(&normalized) == Direction::Rtl
}

/// Whether `lang` uses a right-to-left interface layout.
pub fn is_rtl_lang(lang: Lang) -> bool {
    craft_i18n::direction(code(lang)) == Direction::Rtl
}

/// Whether the active interface language uses a right-to-left layout.
pub fn is_rtl() -> bool {
    is_rtl_lang(current())
}

/// Draw the interface in `lang` from now on (on this thread).
pub fn set_current(lang: Lang) {
    CURRENT.with(|current| current.set(lang));
}

/// The language the interface is drawn in.
pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

/// `source` in the language the interface is drawn in; `source` itself when there is no translation.
pub fn t(source: &str) -> &str {
    I18N.t(current(), source)
}

/// `template` in the interface language with its `{name}` placeholders filled from `args`: the [`Translate`] that
/// craft-update's updater words its messages with.
///
/// [`Translate`]: craft_update::translate::Translate
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    craft_i18n::fmt(t(template), args)
}

/// `n` things in the interface language: the catalog's plural forms for `one` / `other` (English, `{n}` for the
/// count), or the English form that fits `n`.
pub fn plural(n: u64, one: &str, other: &str) -> String {
    I18N.trn(current(), n, one, other)
}

/// The embedded catalogs, shared: what the craft-ui host words its built-in text with.
pub fn shared() -> Arc<I18n> {
    Arc::clone(&I18N)
}

/// The label of the command `id` in the language the interface is drawn in; `english` when there is no translation.
pub fn tid<'a>(id: &str, english: &'a str) -> &'a str {
    I18N.tid(current(), id, english)
}

/// A command's label in the interface language, wherever it is shown (menus, the shortcut list, messages): the
/// command table's English label with `...` written as `…`, the form the menus show and the catalogs key on, looked
/// up by the command's id.
pub fn command_label(id: &str, english: &str) -> String {
    let english = english.replace("...", "…");
    tid(id, &english).to_owned()
}

/// The languages this build offers, English first: each one's `language` preference value and its name in itself.
pub fn languages() -> Vec<(&'static str, &'static str)> {
    let i18n: &'static I18n = &I18N;
    i18n.languages().into_iter().map(|lang| (i18n.code(lang), i18n.name(lang))).collect()
}

/// The `language` preference value of `lang` ("en", "ja").
pub fn code(lang: Lang) -> &'static str {
    let i18n: &'static I18n = &I18N;
    i18n.code(lang)
}

/// The name of `lang` in itself ("English", "日本語").
pub fn name(lang: Lang) -> &'static str {
    let i18n: &'static I18n = &I18N;
    i18n.name(lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_this_build_does_not_offer_follows_the_system_like_auto() {
        assert_eq!(resolve("xx-not-a-language"), resolve(SYSTEM));
        assert_eq!(resolve(""), resolve(SYSTEM));
    }

    #[test]
    fn command_labels_use_the_catalog_form_of_an_ellipsis() {
        for info in crate::commands::COMMANDS.iter().filter(|info| info.label.ends_with("...")) {
            let label = command_label(info.id, info.label);
            assert!(!label.contains("...") && label.ends_with('…'), "{}: {label:?}", info.id);
        }
    }

    #[test]
    fn every_offered_language_is_a_preference_that_selects_it() {
        let offered = languages();
        assert_eq!(offered.first().map(|(code, _)| *code), Some("en"), "English is always offered, first");
        for (code, _) in offered {
            assert_eq!(super::code(resolve(code)), code);
        }
    }

    #[test]
    fn rtl_direction_and_legacy_hebrew_aliases_normalize_cleanly() {
        assert_eq!(normalize_legacy_tag("iw"), "he");
        assert_eq!(normalize_legacy_tag("iw-IL"), "he-IL");
        assert_eq!(normalize_legacy_tag("iw_IL.UTF-8"), "he-IL");
        assert!(is_rtl_code("he"));
        assert!(is_rtl_code("he-IL"));
        assert!(is_rtl_code("iw"));
        assert!(is_rtl_code("iw_IL.UTF-8"));
        assert!(!is_rtl_code("en-US"));
        assert!(!is_rtl_code("x-he"));
        assert!(!is_rtl_code(""));
        assert!(!is_rtl_lang(Lang::EN));

        let offered = languages();
        if offered.iter().any(|(c, _)| *c == "he") {
            let he = resolve("he");
            assert!(is_rtl_lang(he));
            assert_eq!(resolve("iw"), he);
            assert_eq!(resolve("iw-IL"), he);
            assert_eq!(resolve("iw_IL.UTF-8"), he);
            assert_eq!(name(he), "עברית");

            let prev = current();
            set_current(he);
            let ctx = egui::Context::default();
            crate::apply_theme(&ctx, &crate::Tokens::dark());
            assert!(ctx.global_style().right_to_left, "Hebrew UI must enable right_to_left style");
            set_current(Lang::EN);
            crate::apply_theme(&ctx, &crate::Tokens::dark());
            assert!(!ctx.global_style().right_to_left, "English UI must keep left-to-right style");
            set_current(prev);
        }
    }

    #[test]
    fn auto_preference_normalizes_legacy_system_locale_aliases() {
        let entries: &[(&str, &str, &str)] = &[("ar", "", "Export\tتصدير\n"), ("he", "", "Export\tייצוא\n")];
        let (catalog, problems) = I18n::new(entries, &["en", "ar", "he"]);
        assert!(problems.is_empty(), "unexpected catalog problems: {problems:?}");

        let he = catalog.from_code("he").expect("he catalog should be offered");
        let lang_iw = |key: &str| (key == "LANG").then(|| "iw_IL.UTF-8".to_owned());
        assert_eq!(resolve_with(&catalog, SYSTEM, &lang_iw), he);
        assert_eq!(resolve_with(&catalog, "", &lang_iw), he);

        let lc_all_c = |key: &str| match key {
            "LC_ALL" => Some("C.UTF-8".to_owned()),
            "LANG" => Some("iw_IL.UTF-8".to_owned()),
            _ => None,
        };
        assert_eq!(resolve_with(&catalog, SYSTEM, &lc_all_c), Lang::EN);

        let language_list = |key: &str| match key {
            "LANGUAGE" => Some("xx_XX:iw_IL.UTF-8".to_owned()),
            "LANG" => Some("en_US.UTF-8".to_owned()),
            _ => None,
        };
        assert_eq!(resolve_with(&catalog, SYSTEM, &language_list), he);
    }

    #[test]
    fn wasm_offers_rtl_catalogs_only_when_script_fonts_are_embedded() {
        let entries: &[(&str, &str, &str)] = &[("ar", "", "Export\tتصدير\n"), ("fr", "", "Export\tExporter\n"), ("he", "", "Export\tייצוא\n")];

        assert_eq!(offered_codes(false, entries, |_| false), vec!["en", "ar", "fr", "he"]);
        assert_eq!(offered_codes(true, entries, |_| false), vec!["en", "fr"]);
        assert_eq!(offered_codes(true, entries, |script| script == "Hebr"), vec!["en", "fr", "he"]);
    }
}
