//! One encrypted snapshot per Windows user. No plaintext journals or backups.
use crate::Book;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::{null, null_mut},
    sync::{Mutex, MutexGuard},
};
use windows_sys::Win32::{
    Foundation::{LocalFree, ERROR_SHARING_VIOLATION},
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
    Storage::FileSystem::{
        GetDriveTypeW, MoveFileExW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_READ, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    },
};

const DATA: &str = "notizen.dat";
const TEMP: &str = "notizen.tmp";
const LOCK: &str = "instanz.lock";
const MAX_BYTES: usize = 256 * 1024 * 1024;
const TOO_LARGE: &str = "Die lokale Datei ist zu groß (maximal 256 MiB).";

pub struct Store {
    dir: PathBuf,
    // The operating system releases this exclusive handle even on a crash.
    _lock: File,
    // A snapshot of the ciphertext lets us detect external changes before replacing it.
    current: Mutex<Option<Vec<u8>>>,
}

impl Store {
    pub fn open() -> Result<Self, String> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or("Das lokale Windows-Benutzerverzeichnis fehlt.")?;
        Self::open_profile(&base)
    }

    pub(crate) fn open_profile(base: &Path) -> Result<Self, String> {
        if !local_path(base) {
            return Err("StickyCraft braucht einen lokalen Windows-Profilordner.".into());
        }
        Self::open_in(base.join("StickyCraft"))
    }

    pub(crate) fn open_in(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| format!("Speicherordner nicht verfügbar. {e}"))?;
        let meta = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("Der Speicherordner darf keine Verknüpfung sein.".into());
        }
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dir.join(LOCK))
            .map_err(|e| {
                if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) {
                    "StickyCraft ist bereits geöffnet.".to_owned()
                } else {
                    format!("Der Speicherordner lässt sich nicht sperren. {e}")
                }
            })?;
        Ok(Self {
            dir,
            _lock: lock,
            current: Mutex::new(None),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn session(&self) -> Result<MutexGuard<'_, Option<Vec<u8>>>, String> {
        self.current
            .lock()
            .map_err(|_| "Speichern unterbrochen. Bitte neu starten.".into())
    }

    pub fn load(&self) -> Result<Option<Book>, String> {
        let mut current = self.session()?;
        let data = self.dir.join(DATA);
        let temp = self.dir.join(TEMP);
        let (mut bytes, recovery) = match read_file(&data)? {
            Some(bytes) => (bytes, false),
            None => match read_file(&temp)? {
                Some(bytes) => (bytes, true),
                None => {
                    *current = None;
                    return Ok(None);
                }
            },
        };
        let plain = dpapi(&mut bytes, false)?;
        let book: Book = serde_json::from_slice(plain.bytes())
            .map_err(|_| "Unlesbares Notizformat. Die Datei bleibt erhalten.")?;
        book.validate()?;
        // An interrupted very first save can leave the sole valid copy in TEMP.
        // If a committed copy exists it always wins over a partial write.
        if recovery {
            commit(&temp, &data, false)?;
        } else {
            remove_if_present(&temp)?;
        }
        *current = Some(bytes);
        Ok(Some(book))
    }

    fn check_unchanged(&self, current: &Option<Vec<u8>>) -> Result<(), String> {
        if read_file(&self.dir.join(DATA))? != *current {
            return Err("Die Notizdatei wurde außerhalb von StickyCraft geändert. Sie wird nicht überschrieben.".into());
        }
        Ok(())
    }

    pub fn save(&self, book: &Book) -> Result<(), String> {
        let mut current = self.session()?;
        book.validate()?;
        let mut plain =
            serde_json::to_vec(book).map_err(|_| "Notizen lassen sich nicht kodieren.")?;
        let sealed = dpapi(&mut plain, true);
        wipe(&mut plain);
        drop(plain);
        let sealed = sealed?;
        if sealed.bytes().len() > MAX_BYTES {
            return Err(TOO_LARGE.into());
        }
        let temp = self.dir.join(TEMP);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&temp)
            .map_err(|e| format!("Neue Notizdatei nicht schreibbar. {e}"))?;
        let written = file.write_all(sealed.bytes()).and_then(|_| file.sync_all());
        drop(file);
        let result = written
            .map_err(|e| format!("Speichern fehlgeschlagen. {e}"))
            .and_then(|_| self.check_unchanged(&current))
            .and_then(|_| commit(&temp, &self.dir.join(DATA), current.is_some()));
        if let Err(error) = result {
            let _ = fs::remove_file(temp);
            return Err(error);
        }
        *current = Some(sealed.bytes().to_vec());
        Ok(())
    }

    pub fn erase(&self) -> Result<(), String> {
        let mut current = self.session()?;
        self.check_unchanged(&current)?;
        remove_if_present(&self.dir.join(TEMP))?;
        remove_if_present(&self.dir.join(DATA))?;
        *current = None;
        Ok(())
    }
}

fn local_path(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    // Require a drive with an absolute, non-root directory. Reject parent hops
    // and NTFS stream names before any attempt to create the profile folder.
    if parts.next() != Some(Component::RootDir) || path.file_name().is_none() {
        return false;
    }
    if !parts.all(|part| matches!(part, Component::Normal(name) if !name.encode_wide().any(|c| c == b':' as u16))) {
        return false;
    }
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    // A local volume (removable, fixed or RAM disk), never a mapped network drive.
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6)
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Notizdatei lässt sich nicht öffnen. {e}")),
    };
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Die Notizdatei muss eine reguläre Datei sein.".into());
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err(TOO_LARGE.into());
    }
    let mut bytes = vec![0; meta.len() as usize];
    (&file)
        .read_exact(&mut bytes)
        .map_err(|e| format!("Lesefehler. {e}"))?;
    Ok(Some(bytes))
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Lokale Datei lässt sich nicht entfernen. {e}")),
    }
}

fn commit(temp: &Path, data: &Path, replace: bool) -> Result<(), String> {
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let temp = wide(temp);
    let data = wide(data);
    let flags = MOVEFILE_WRITE_THROUGH
        | if replace {
            MOVEFILE_REPLACE_EXISTING
        } else {
            0
        };
    // Both names are in the same directory. Allow no fallback to copy-and-delete.
    if unsafe { MoveFileExW(temp.as_ptr(), data.as_ptr(), flags) } == 0 {
        return Err(format!(
            "Speichern fehlgeschlagen. {}",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // Avoid losing the scrub to dead-store elimination.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

struct DpapiBuffer {
    blob: CRYPT_INTEGER_BLOB,
    plaintext: bool,
}

impl DpapiBuffer {
    fn bytes(&self) -> &[u8] {
        // Only constructed after DPAPI succeeded. The allocation lives until Drop.
        unsafe { std::slice::from_raw_parts(self.blob.pbData, self.blob.cbData as usize) }
    }
}

impl Drop for DpapiBuffer {
    fn drop(&mut self) {
        unsafe {
            if self.plaintext {
                wipe(std::slice::from_raw_parts_mut(
                    self.blob.pbData,
                    self.blob.cbData as usize,
                ));
            }
            LocalFree(self.blob.pbData.cast());
        }
    }
}

fn dpapi(input: &mut [u8], protect: bool) -> Result<DpapiBuffer, String> {
    if input.len() > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    if input.is_empty() {
        return Err("Die Notizdatei ist leer und wird nicht überschrieben.".into());
    }
    let source = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut blob = CRYPT_INTEGER_BLOB::default();
    // Current Windows user scope. No machine-wide key or interactive prompts.
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &source,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob,
            )
        } else {
            CryptUnprotectData(
                &source,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob,
            )
        }
    };
    if ok == 0 || blob.pbData.is_null() {
        return Err(if protect {
            "Windows konnte die Notizen nicht verschlüsseln."
        } else {
            "Öffnen fehlgeschlagen. Windows-Konto prüfen. Die Datei bleibt erhalten."
        }
        .into());
    }
    Ok(DpapiBuffer {
        blob,
        plaintext: !protect,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
            fs::create_dir_all(&parent).unwrap();
            loop {
                let id = NEXT.fetch_add(1, Ordering::Relaxed);
                let dir = parent.join(format!("Prüfung {}-{id}", std::process::id()));
                match fs::create_dir(&dir) {
                    Ok(()) => return Self(dir),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("Testordner fehlt. {e}"),
                }
            }
        }

        fn store(&self) -> Store {
            Store::open_in(self.0.clone()).unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let app = self.0.join("StickyCraft");
            for dir in [&app, &self.0] {
                for name in [DATA, TEMP, LOCK] {
                    let _ = fs::remove_file(dir.join(name));
                }
                let _ = fs::remove_dir(dir);
            }
        }
    }

    #[test]
    fn refuses_unc_and_relative_paths() {
        for path in [
            r"\\host\share",
            r"\\?\UNC\host\share",
            r"\\.\C:\Profiles",
            "",
            "notes",
            r"C:relative",
            r"\foo",
            r"C:\",
            r"C:\Profiles\..\Other",
            r"C:\Profiles\Local:stream",
        ] {
            assert!(!local_path(Path::new(path)));
        }
    }

    #[test]
    fn profile_uses_app_subfolder_and_saves_empty_settings() {
        let scratch = Scratch::new();
        let profile = Store::open_profile(&scratch.0).unwrap();
        assert_eq!(profile.dir(), scratch.0.join("StickyCraft"));
        assert!(profile.load().unwrap().is_none());
        assert!(!profile.dir().join(DATA).exists());
        let book = Book {
            dark: true,
            font: 20,
            default_color: 3,
            ..Book::default()
        };
        assert!(book.notes.is_empty());
        profile.save(&book).unwrap();
        assert!(profile.dir().join(DATA).is_file());
        assert!(!profile.dir().join(TEMP).exists());
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
        drop(profile);
        let reopened = Store::open_profile(&scratch.0).unwrap();
        let loaded = reopened.load().unwrap().unwrap();
        assert!(loaded.notes.is_empty());
        assert!(loaded.dark);
        assert_eq!((loaded.font, loaded.default_color), (20, 3));
    }

    #[test]
    fn separate_unicode_profile_folders_isolate_saves_and_deletions() {
        // Simulate two LOCALAPPDATA paths without changing the environment.
        // The DPAPI principal is the same Windows test user in both cases.
        let first = Scratch::new();
        let second = Scratch::new();
        let a = Store::open_profile(&first.0).unwrap();
        let b = Store::open_profile(&second.0).unwrap();
        assert!(a.load().unwrap().is_none());
        assert!(b.load().unwrap().is_none());
        assert!(Store::open_profile(&first.0).is_err());
        let mut book = Book::default();
        let id = book.create(1);
        let text = "Vertraulicher Prüfzettel 走 𠮷";
        book.get_mut(id).unwrap().doc = crate::model::Rich::from(text);
        a.save(&book).unwrap();
        let sealed = fs::read(a.dir().join(DATA)).unwrap();
        assert!(!sealed.windows(text.len()).any(|s| s == text.as_bytes()));
        assert!(b.load().unwrap().is_none());
        b.save(&Book::default()).unwrap();
        b.erase().unwrap();
        drop(a);
        drop(b);
        let a = Store::open_profile(&first.0).unwrap();
        let b = Store::open_profile(&second.0).unwrap();
        assert!(b.load().unwrap().is_none());
        assert_eq!(a.load().unwrap().unwrap().get(id).unwrap().doc.text, text);
        a.erase().unwrap();
        drop(a);
        assert!(Store::open_profile(&first.0)
            .unwrap()
            .load()
            .unwrap()
            .is_none());
    }

    #[test]
    fn interrupted_profile_save_recovers_the_actual_note() {
        let scratch = Scratch::new();
        let store = Store::open_profile(&scratch.0).unwrap();
        let mut book = Book::default();
        let id = book.create(3);
        book.get_mut(id).unwrap().doc = crate::model::Rich::from("Erster Zettel\n☑ Erledigt");
        store.save(&book).unwrap();
        let temp = store.dir().join(TEMP);
        let data = store.dir().join(DATA);
        drop(store);
        fs::rename(&data, &temp).unwrap();
        let recovered = Store::open_profile(&scratch.0)
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(recovered.get(id).unwrap().doc, book.get(id).unwrap().doc);
        assert!(data.exists());
        assert!(!temp.exists());
    }

    #[test]
    fn incomplete_first_write_is_never_replaced_with_an_empty_book() {
        let scratch = Scratch::new();
        let store = Store::open_profile(&scratch.0).unwrap();
        let temp = store.dir().join(TEMP);
        fs::write(&temp, b"partial").unwrap();
        assert!(store.load().is_err());
        assert!(store.save(&Book::default()).is_err());
        assert_eq!(fs::read(temp).unwrap(), b"partial");
        assert!(!store.dir().join(DATA).exists());
    }

    #[test]
    fn occupied_app_folder_does_not_redirect_or_overwrite() {
        let scratch = Scratch::new();
        let file = scratch.0.join("StickyCraft");
        fs::write(&file, b"reserved").unwrap();
        assert!(Store::open_profile(&scratch.0).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"reserved");
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn lock_excludes_other_instances_until_drop() {
        let scratch = Scratch::new();
        let store = scratch.store();
        assert!(Store::open_in(scratch.0.clone()).is_err());
        drop(store);
        let _second = scratch.store();
    }

    #[test]
    fn first_save_restart_replace_and_erase() {
        let scratch = Scratch::new();
        let store = scratch.store();
        assert!(store.load().unwrap().is_none());
        let book = Book::default();
        let expected = serde_json::to_value(&book).unwrap();
        store.save(&book).unwrap();
        let data = store.dir().join(DATA);
        let first = fs::read(&data).unwrap();
        assert!(serde_json::from_slice::<Book>(&first).is_err());
        drop(store);
        let store = scratch.store();
        let reloaded = store.load().unwrap().unwrap();
        assert_eq!(serde_json::to_value(&reloaded).unwrap(), expected);
        store.save(&reloaded).unwrap();
        assert_ne!(first, fs::read(&data).unwrap());
        assert!(!store.dir().join(TEMP).exists());
        store.erase().unwrap();
        store.erase().unwrap();
        assert!(store.load().unwrap().is_none());
        assert!(!data.exists());
        store.save(&book).unwrap();
        assert!(store.load().unwrap().is_some());
    }

    #[test]
    fn unicode_roundtrip_and_private_contents() {
        let original = "Überweisung • 日記 • 🔑 9604";
        let mut bytes = original.as_bytes().to_vec();
        let mut cipher = dpapi(&mut bytes, true).unwrap().bytes().to_vec();
        assert!(!cipher.windows(bytes.len()).any(|w| w == bytes));
        assert_eq!(
            dpapi(&mut cipher, false).unwrap().bytes(),
            original.as_bytes()
        );
    }

    #[test]
    fn stale_temp_never_overrides_committed_data() {
        let scratch = Scratch::new();
        let store = scratch.store();
        store.save(&Book::default()).unwrap();
        let temp = store.dir().join(TEMP);
        fs::write(&temp, b"partial").unwrap();
        assert!(store.load().unwrap().is_some());
        assert!(!temp.exists());
    }

    #[test]
    fn interrupted_first_save_can_be_recovered() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let data = store.dir().join(DATA);
        let temp = store.dir().join(TEMP);
        store.save(&Book::default()).unwrap();
        drop(store);
        fs::rename(&data, &temp).unwrap();
        assert!(scratch.store().load().unwrap().is_some());
        assert!(!temp.exists());
        assert!(data.exists());
    }

    #[test]
    fn failed_commit_preserves_old_data_and_allows_retry() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let book = Book::default();
        store.save(&book).unwrap();
        let data = store.dir().join(DATA);
        let old = fs::read(&data).unwrap();
        // A reader denying FILE_SHARE_DELETE forces MoveFileExW to fail.
        let reader = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&data)
            .unwrap();
        assert!(store.save(&book).is_err());
        assert!(store.erase().is_err());
        assert!(!store.dir().join(TEMP).exists());
        assert_eq!(fs::read(&data).unwrap(), old);
        drop(reader);
        store.save(&book).unwrap();
        assert!(store.load().unwrap().is_some());
    }

    #[test]
    fn corruption_or_unexpected_replacement_blocks_save() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let data = store.dir().join(DATA);
        let book = Book::default();
        store.save(&book).unwrap();
        fs::write(&data, b"other").unwrap();
        assert!(store.save(&book).is_err());
        drop(store);
        let store = scratch.store();
        let bad_json = dpapi(&mut b"bad JSON".to_vec(), true).unwrap();
        for bad in [b"other".as_slice(), b"", bad_json.bytes()] {
            fs::write(&data, bad).unwrap();
            assert!(store.load().is_err());
            assert!(store.save(&book).is_err());
            assert_eq!(fs::read(&data).unwrap(), bad);
        }
    }
}
