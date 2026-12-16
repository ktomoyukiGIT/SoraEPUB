//! フォントファイルの場所を返さず、端末のフォントファミリー名だけを取得する。
use std::collections::BTreeSet;
use std::process::Command;

fn clean_families(names: Vec<String>) -> Vec<String> {
    names
        .into_iter()
        .map(|name| name.trim().to_string())
        .filter(|name| {
            !name.is_empty()
                && name.len() <= 400
                && !name.starts_with(['.', '@'])
                && !name
                    .chars()
                    .any(|c| c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>'))
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn installed_families() -> Result<Vec<String>, String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("/usr/bin/osascript");
        command.args(["-l", "JavaScript", "-e", "ObjC.import('AppKit'); JSON.stringify(ObjC.deepUnwrap($.NSFontManager.sharedFontManager.availableFontFamilies))"]);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("powershell.exe");
        command.creation_flags(0x08000000); // フォント取得のためのコンソールを表示しない。
        command.args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding; Add-Type -AssemblyName System.Drawing; $names = @((New-Object System.Drawing.Text.InstalledFontCollection).Families | ForEach-Object { $_.Name }); ConvertTo-Json -InputObject $names -Compress"]);
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = {
        let mut command = Command::new("fc-list");
        command.args(["--format", "%{family[0]}\n"]);
        command
    };
    let output = command
        .output()
        .map_err(|_| "フォント一覧を取得できませんでした".to_string())?;
    if !output.status.success() {
        return Err("フォント一覧を取得できませんでした".into());
    }
    let text = String::from_utf8(output.stdout).map_err(|_| "フォント名を読み取れませんでした")?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let names = serde_json::from_str::<Vec<String>>(text.trim_start_matches('\u{feff}').trim())
        .map_err(|_| "フォント一覧を読み取れませんでした")?;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let names = text.lines().map(str::to_string).collect();
    let names = clean_families(names);
    if names.is_empty() {
        return Err("利用できるフォントが見つかりませんでした".into());
    }
    Ok(names)
}

#[tauri::command]
pub(crate) async fn font_families() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(installed_families)
        .await
        .map_err(|_| "フォント一覧を取得できませんでした".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_names_only_sorted_without_duplicates_or_hidden_fonts() {
        assert_eq!(
            clean_families(vec![
                " 明朝 ".into(),
                "Sans".into(),
                "明朝".into(),
                "".into(),
                ".Hidden".into(),
                "@Vertical".into(),
                "bad\nname".into()
            ]),
            vec!["Sans", "明朝"]
        );
    }
    #[test]
    fn current_os_can_enumerate_installed_fonts() {
        let names = installed_families().expect("現在のOSのフォント一覧");
        assert!(!names.is_empty());
    }
}
