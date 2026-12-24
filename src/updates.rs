use crate::MainWindow;
use semver::Version;
use slint::ComponentHandle;

fn newest(json: &str, installed: &Version) -> Option<Version> {
    let list: serde_json::Value = serde_json::from_str(json).ok()?;
    list.as_array()?
        .iter()
        .filter_map(|release| {
            if release["draft"] != false {
                return None;
            }
            let tag = release["tag_name"].as_str()?.strip_prefix('v')?;
            let version = Version::parse(tag).ok()?;
            let installer = format!("Sobrou-{version}-Setup-x64.exe");
            let assets = release["assets"].as_array()?;
            if !assets
                .iter()
                .any(|a| a["name"] == installer && a["state"] == "uploaded")
            {
                return None;
            }
            Some(version)
        })
        .filter(|v| v.cmp_precedence(installed).is_gt())
        .max()
}

fn request() -> windows::core::Result<
    windows_future::IAsyncOperationWithProgress<
        windows::core::HSTRING,
        windows::Web::Http::HttpProgress,
    >,
> {
    use windows::{Foundation::Uri, Web::Http::HttpClient};
    let client = HttpClient::new()?;
    client
        .DefaultRequestHeaders()?
        .TryAppendWithoutValidation(&"User-Agent".into(), &"Sobrou-Desktop".into())?;
    let url = Uri::CreateUri(
        &"https://api.github.com/repos/Thiago-Roqu3/Sobrou-Desktop/releases?per_page=20".into(),
    )?;
    client.GetStringAsync(&url)
}

pub fn check(ui: &MainWindow) {
    let weak = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let Ok(operation) = request() else { return };
        let Ok(body) = operation.await else { return };
        let installed = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
        if let Some(ui) = weak.upgrade()
            && ui.get_mode() == 2
            && ui.get_updates()
            && let Some(version) = newest(&body.to_string(), &installed)
        {
            ui.set_available(version.to_string().into());
        }
    });
}

pub fn open(ui: &MainWindow) -> windows::core::Result<()> {
    if let Ok(version) = Version::parse(&ui.get_available()) {
        let url = format!("https://github.com/Thiago-Roqu3/Sobrou-Desktop/releases/tag/v{version}");
        let uri = windows::Foundation::Uri::CreateUri(&url.into())?;
        windows::System::Launcher::LaunchUriAsync(&uri)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_releases() {
        let installed = Version::parse("0.0.4-beta").unwrap();
        let mut list = vec![];
        for tag in [
            "0.0.3-beta",
            "0.0.4-beta",
            "0.0.4+dev",
            "0.0.10-beta",
            "0.0.9-beta",
            "1.0.0",
            "invalid",
        ] {
            list.push(serde_json::json!({"draft":tag=="1.0.0","tag_name":format!("v{tag}"),"assets":[{"name":format!("Sobrou-{tag}-Setup-x64.exe"),"state":"uploaded"}]}));
        }
        list.push(serde_json::json!({"draft":false,"tag_name":"v2.0.0","assets":[]}));
        let body = serde_json::to_string(&list).unwrap();
        let latest = newest(&body, &installed).unwrap();
        assert_eq!(latest.to_string(), "0.0.10-beta");
        assert!(newest(&body, &latest).is_none());
        assert!(newest("bad json", &installed).is_none());
    }
    #[test]
    #[ignore = "Requires GitHub"]
    fn github_live() {
        let body = request().unwrap().join().unwrap().to_string();
        let version = newest(&body, &Version::new(0, 0, 0)).unwrap();
        println!("Latest installer: {version}");
    }
}
