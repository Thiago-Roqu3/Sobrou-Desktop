use slint::winit_030::{
    WinitWindowAccessor,
    winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
use std::{fs, io::Write, path::Path};
use windows::{
    Security::{
        Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier},
        Cryptography::{CryptographicBuffer as Buffer, DataProtection::DataProtectionProvider},
    },
    Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
    core::{Array, factory},
};
use zeroize::{Zeroize, Zeroizing};

// DPAPI-NG binds the random SQLCipher secret to the current Windows user.
pub fn key(path: &Path) -> Result<Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
    let file = path.with_extension("key");
    let secret = if file.try_exists()? {
        let encrypted = Buffer::CreateFromByteArray(&fs::read(file)?)?;
        DataProtectionProvider::new()?
            .UnprotectAsync(&encrypted)?
            .join()?
    } else {
        if path.try_exists()? {
            return Err("Missing protected key".into());
        }
        let fresh = Buffer::GenerateRandom(32)?;
        let provider = DataProtectionProvider::CreateOverloadExplicit(&"LOCAL=user".into())?;
        let encrypted = provider.ProtectAsync(&fresh)?.join()?;
        let mut bytes = Array::new();
        Buffer::CopyToByteArray(&encrypted, &mut bytes)?;
        let mut handle = fs::File::create_new(file)?;
        handle.write_all(&bytes)?;
        handle.sync_all()?;
        fresh
    };
    let mut bytes = Array::new();
    Buffer::CopyToByteArray(&secret, &mut bytes)?;
    let key = Zeroizing::new(bytes.to_vec());
    bytes[..].zeroize();
    if key.len() != 32 {
        return Err("Invalid key".into());
    }
    Ok(key)
}

pub async fn verify(window: &slint::Window) -> Option<bool> {
    let hwnd = window.with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    })??;
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().ok()?;
    // SAFETY: the live Slint window owns this HWND and the requested WinRT
    // result type is the one specified by IUserConsentVerifierInterop.
    let operation: windows_future::IAsyncOperation<UserConsentVerificationResult> = unsafe {
        interop
            .RequestVerificationForWindowAsync(hwnd, &"Sobrou Desktop".into())
            .ok()?
    };
    Some(operation.await.ok()? == UserConsentVerificationResult::Verified)
}

#[test]
fn protected_key_lifecycle() {
    let folder = std::env::temp_dir().join(format!(
        "sobrou-key-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    fs::create_dir(&folder).unwrap();
    let path = folder.join("sample.db");
    let file = path.with_extension("key");
    let original = key(&path).unwrap();
    assert_eq!(original.len(), 32);
    assert!(
        !fs::read(&file)
            .unwrap()
            .windows(32)
            .any(|w| w == original.as_slice())
    );
    assert!(key(&path).unwrap().as_slice() == original.as_slice());
    drop(crate::data::open(&path, &original).unwrap());
    fs::remove_file(&file).unwrap();
    assert!(key(&path).is_err());
    assert!(!file.exists());
    fs::remove_file(path).unwrap();
    fs::remove_dir(folder).unwrap();
}
