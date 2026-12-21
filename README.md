<div align="center">
  <img src="assets/disk_manager.png" width="104" alt="Server HDD">
  <h1>Disk Manager</h1>
  <p>Disk usage analyzer for Windows · Windows 向けディスク使用量アナライザー</p>
</div>

## 0.9.2 · Rust edition

Scan a drive or folder, sort the results by size, date, name, type or category, and double-click an item to reveal it in Explorer. The app runs without Python. A separate worker stores results in SQLite while the interface displays pages of 250 items.

ドライブやフォルダーをスキャンし、サイズ・更新日・名前・種類・カテゴリで並べ替えられます。項目をダブルクリックするとエクスプローラーで開きます。Python は不要です。SQLite への書き込みは別スレッドで行い、結果を 250 件ずつ表示します。

- **Quick mode** shows folders before their sizes are known. Both modes walk the entire selected tree.
- **Search** matches a substring of the full path. Separate exclusions with commas or semicolons.
- **Auto refresh** starts a scan and watches the selected tree for filesystem changes. Changes trigger a new scan at most once every 30 seconds after the last run. Stop also disables monitoring. Drive capacity is refreshed independently every three seconds.
- **Stop** returns to the previous saved scan. The new database is stored at `%LOCALAPPDATA%\DiskManager\index-rust.sqlite3`. Legacy indexes are left untouched.
- **Sizes** are logical bytes. Hard links count per path. Inaccessible folders are marked incomplete. The scanner skips symbolic links, directory reparse points, System Volume Information, Windows.old and $Recycle.Bin.

## Build on Windows / Windows でのビルド

Install stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. Run these commands from the repository root in PowerShell.

```powershell
cargo test --locked
cargo build --release --locked
Copy-Item .\target\release\disk-manager.exe .\DiskManager.exe
.\DiskManager.exe
```

The Windows resource compiler embeds the multi-resolution ICO. The window uses the matching PNG. Both are in [assets](assets/).

## Updates / 更新

The Windows app checks [latest.json](latest.json) on startup. Installation requires user confirmation and a SHA-256 match. The manifest tracks published releases only. For a new release, upload DiskManager.exe and update the manifest manually with its URL, version and SHA-256.

[MIT License](LICENSE)
