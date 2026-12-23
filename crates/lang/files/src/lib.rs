//! [`lang_files!`]: a crate's language files, whichever there are.

use std::path::Path;

use proc_macro::TokenStream;

/// The files of the crate's `lang/` folder, compiled in:
/// `&[("en", "{…}"), …]`, each by its name without `.json`, English first.
/// What is in the folder is taken, so a language is added by adding its file.
///
/// In a build for WASM there are none: a game built so has its files from
/// its package, and they would only be in it twice.
///
/// It does not build without `lang/en.json`. The compiler looks into the
/// folder again when the crate is built again, which a new file alone does
/// not bring about; one that changed does.
#[proc_macro]
pub fn lang_files(input: TokenStream) -> TokenStream {
    let list = if input.is_empty() { list() } else { Err("lang_files! takes nothing".to_string()) };
    let code = match list {
        Ok(codes) => {
            let file = |code: &String| {
                format!("({code:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/lang/{code}.json\"))),")
            };
            let files: String = codes.iter().map(file).collect();
            format!(
                "{{ #[cfg(target_arch = \"wasm32\")] const FILES: &[(&str, &str)] = &[]; \
                 #[cfg(not(target_arch = \"wasm32\"))] const FILES: &[(&str, &str)] = &[{files}]; FILES }}"
            )
        }
        Err(problem) => format!("compile_error!({problem:?})"),
    };
    code.parse().expect("it is written above")
}

/// The names of the files, without `.json`.
fn list() -> Result<Vec<String>, String> {
    // The crate that is being compiled, as cargo tells every macro.
    let folder = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "lang_files! needs cargo".to_string())?;
    let folder = Path::new(&folder).join("lang");
    let entries = std::fs::read_dir(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut codes = Vec::new();
    for entry in entries {
        let name = entry.map_err(|error| format!("{}: {error}", folder.display()))?.file_name();
        codes.extend(name.to_str().and_then(|name| name.strip_suffix(".json")).map(str::to_string));
    }
    codes.sort_by_key(|code| (code != "en", code.clone()));
    if codes.first().is_none_or(|code| code != "en") {
        return Err(format!("there is no {}", folder.join("en.json").display()));
    }
    Ok(codes)
}
