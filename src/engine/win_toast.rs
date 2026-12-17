use std::path::{Path, PathBuf};

use windows::core::{ComInterface, Result, HSTRING, PWSTR};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath,
    SetCurrentProcessExplicitAppUserModelID, ShellLink, KF_FLAG_DEFAULT,
};

const APP_ID: &str = "Ixo";
const SHORTCUT_NAME: &str = "Ixo.lnk";
const ICON_NAME: &str = "ixo.ico";
const ICON_BYTES: &[u8] = include_bytes!("../../assets/ixo.ico");

fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(' '),
            c if c.is_control() => {}
            c => escaped.push(c),
        }
    }
    escaped
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file:///");
    for ch in path.to_string_lossy().chars() {
        match ch {
            '\\' => uri.push('/'),
            ' ' => uri.push_str("%20"),
            '%' => uri.push_str("%25"),
            '#' => uri.push_str("%23"),
            c => uri.push(c),
        }
    }
    uri
}

fn toast_xml(title: &str, body: &str, host: &str, icon: Option<&Path>) -> String {
    let logo = icon
        .map(|path| {
            format!(
                "<image placement=\"appLogoOverride\" src=\"{}\"/>",
                escape_xml(&file_uri(path))
            )
        })
        .unwrap_or_default();
    let source = if host.is_empty() {
        String::new()
    } else {
        format!(
            "<text placement=\"attribution\">{}</text>",
            escape_xml(host)
        )
    };
    format!(
        "<toast><visual><binding template=\"ToastGeneric\">{logo}<text>{}</text><text>{}</text>{source}</binding></visual></toast>",
        escape_xml(title),
        escape_xml(body)
    )
}

fn shortcut_path() -> Result<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let folder = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast_const().cast()));
        Ok(PathBuf::from(folder.map_err(|_| windows::core::Error::from_win32())?)
            .join(SHORTCUT_NAME))
    }
}

fn write_icon_file() -> Option<PathBuf> {
    let path = crate::storage::data_dir().join(ICON_NAME);
    let current = std::fs::read(&path).ok();
    if current.as_deref() != Some(ICON_BYTES) {
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, ICON_BYTES).ok()?;
    }
    Some(path)
}

fn write_start_menu_shortcut() -> Result<()> {
    let path = shortcut_path()?;
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_win32())?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        if let Some(parent) = exe.parent() {
            let _ = link.SetWorkingDirectory(&HSTRING::from(parent.as_os_str()));
        }
        if let Some(icon) = write_icon_file() {
            link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
        }
        let store: IPropertyStore = link.cast()?;
        let mut app_id_text: Vec<u16> = APP_ID.encode_utf16().chain(Some(0)).collect();
        let mut app_id: PROPVARIANT = std::mem::zeroed();
        let inner = &mut *app_id.Anonymous.Anonymous;
        inner.vt = VT_LPWSTR;
        inner.Anonymous.pwszVal = PWSTR(app_id_text.as_mut_ptr());
        store.SetValue(&PKEY_AppUserModel_ID, &app_id)?;
        store.Commit()?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(path.as_os_str()), true)?;
    }
    Ok(())
}

pub fn set_process_app_id() {
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
    }
}

pub fn prepare() {
    std::thread::spawn(|| {
        if let Err(err) = write_start_menu_shortcut() {
            eprintln!("[notify] start menu shortcut failed: {err}");
        }
    });
}

pub fn show(title: &str, body: &str, host: &str, icon: Option<&Path>) -> Result<()> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(toast_xml(title, body, host, icon)))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}

#[cfg(test)]
mod tests {
    use super::{escape_xml, file_uri, toast_xml};
    use std::path::Path;

    #[test]
    fn escape_xml_neutralises_markup() {
        assert_eq!(
            escape_xml("<a href=\"x\">Tom & 'Jerry'</a>"),
            "&lt;a href=&quot;x&quot;&gt;Tom &amp; &apos;Jerry&apos;&lt;/a&gt;"
        );
    }

    #[test]
    fn escape_xml_drops_control_characters() {
        assert_eq!(escape_xml("a\u{0}b\u{1b}c\nd"), "abc d");
    }

    #[test]
    fn file_uri_uses_forward_slashes_and_escapes() {
        assert_eq!(
            file_uri(Path::new("C:\\Users\\Ada Lovelace\\100%\\a#b.png")),
            "file:///C:/Users/Ada%20Lovelace/100%25/a%23b.png"
        );
    }

    #[test]
    fn toast_xml_wraps_texts_and_host() {
        let xml = toast_xml("Judul", "Isi <b>", "web.whatsapp.com", None);
        assert!(xml.contains("<text>Judul</text><text>Isi &lt;b&gt;</text>"));
        assert!(xml.contains("<text placement=\"attribution\">web.whatsapp.com</text>"));
        assert!(!xml.contains("<image"));
    }

    #[test]
    fn toast_xml_adds_site_icon_when_available() {
        let xml = toast_xml("A", "B", "example.com", Some(Path::new("C:\\f\\x.png")));
        assert!(xml.contains("<image placement=\"appLogoOverride\" src=\"file:///C:/f/x.png\"/>"));
    }

    #[test]
    fn toast_xml_omits_attribution_for_empty_host() {
        assert!(!toast_xml("A", "B", "", None).contains("attribution"));
    }

    #[test]
    #[ignore]
    fn show_toast_manually() {
        super::show(
            "Ixo tes toast",
            "Jika ini terlihat, toast WinRT bekerja",
            "example.com",
            None,
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(6));
    }
}
