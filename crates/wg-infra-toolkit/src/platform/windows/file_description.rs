//! Nom lisible d'un exécutable (« Google Chrome » plutôt que « chrome »), lu dans ses informations de
//! version comme le fait le Gestionnaire des tâches.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

/// Mémorisé par chemin : la liste des applications est relue à chaque actualisation.
pub fn file_description(path: &str) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    if let Ok(known) = cache.lock() {
        if let Some(description) = known.get(path) {
            return description.clone();
        }
    }
    let description = read_description(path);
    if let Ok(mut known) = cache.lock() {
        known.insert(path.to_string(), description.clone());
    }
    description
}

fn read_description(path: &str) -> Option<String> {
    let path = wide(path);
    // SAFETY : `path` est terminé par zéro ; `block` a la taille annoncée par Windows et vit jusqu'à la fin
    // de la fonction, donc tous les pointeurs renvoyés par `query`, qui désignent son contenu, aussi.
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        // `u16` garantit l'alignement des chaînes lues dans le bloc.
        let mut block = vec![0_u16; (size as usize).div_ceil(2)];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let translation = query(&block, "\\VarFileInfo\\Translation")?;
        let (&language, &code_page) = (translation.first()?, translation.get(1)?);
        let description = query(
            &block,
            &format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription"),
        )?;
        let text = String::from_utf16_lossy(description);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

/// Valeur d'un bloc de version, vue comme une suite d'unités UTF-16.
///
/// # Safety
/// `block` doit avoir été rempli par `GetFileVersionInfoW`.
unsafe fn query<'a>(block: &'a [u16], name: &str) -> Option<&'a [u16]> {
    let is_text = name.starts_with("\\StringFileInfo");
    let name = wide(name);
    let mut value = std::ptr::null_mut();
    let mut length = 0_u32;
    // SAFETY : `block` respecte le contrat de la fonction, `name` est terminé par zéro.
    let found = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            name.as_ptr(),
            &mut value,
            &mut length,
        )
    };
    if found == 0 || value.is_null() || length == 0 {
        return None;
    }
    // La longueur est en caractères pour un texte, en octets pour le reste.
    let units = if is_text {
        length as usize
    } else {
        length as usize / 2
    };
    let start = value.cast::<u16>().cast_const();
    let block_end = block.as_ptr_range().end;
    // Un fichier au bloc de version malformé peut annoncer une longueur qui déborde.
    // SAFETY : `start` pointe dans `block` d'après le contrat de `VerQueryValueW`.
    let available = usize::try_from(unsafe { block_end.offset_from(start) }).ok()?;
    // SAFETY : au plus `available` unités, toutes dans `block`.
    Some(unsafe { std::slice::from_raw_parts(start, units.min(available)) })
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_description_of_a_windows_program() {
        let root = std::env::var("SystemRoot").unwrap();
        assert!(file_description(&format!("{root}\\explorer.exe")).is_some());
        assert_eq!(file_description("C:\\does\\not\\exist.exe"), None);
    }
}
