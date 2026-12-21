pub const SYSTEM_ROOT_NAMES: &[&str] = &[
    "$recycle.bin",
    "boot",
    "efi",
    "msocache",
    "perflogs",
    "recovery",
    "system volume information",
    "windows",
];
pub const SYSTEM_PROGRAM_FILES_CHILDREN: &[&str] = &[
    "common files",
    "internet explorer",
    "microsoft update health tools",
    "windows defender",
    "windows defender advanced threat protection",
    "windows mail",
    "windows media player",
    "windows multimedia platform",
    "windows nt",
    "windows photo viewer",
    "windows portable devices",
    "windows security",
    "windowsapps",
];
pub const SYSTEM_PROGRAMDATA_CHILDREN: &[&str] = &[
    "microsoft",
    "package cache",
    "usoshared",
    "windows defender",
];
pub const LAUNCHER_FILE_NAMES: &[&str] = &[
    "battle.net.exe",
    "eadesktop.exe",
    "ealauncher.exe",
    "epicgameslauncher.exe",
    "galaxyclient.exe",
    "minecraftlauncher.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "steam.exe",
    "ubisoftconnect.exe",
    "upc.exe",
];
const LAUNCHER_FOLDER_SEQUENCES: &[&[&str]] = &[
    &["minecraft launcher"],
    &["program files", "battle.net"],
    &["program files", "blizzard app"],
    &["program files", "ea games", "ea app"],
    &["program files", "electronic arts", "ea desktop"],
    &["program files", "epic games", "launcher"],
    &["program files", "gog galaxy"],
    &["program files", "steam"],
    &["program files", "ubisoft", "ubisoft game launcher"],
    &["program files (x86)", "battle.net"],
    &["program files (x86)", "blizzard app"],
    &["program files (x86)", "epic games", "launcher"],
    &["program files (x86)", "gog galaxy"],
    &["program files (x86)", "steam"],
    &["program files (x86)", "ubisoft", "ubisoft game launcher"],
    &["riot games", "riot client"],
    &["wargaming.net", "game center"],
];
const GAME_LIBRARY_SEQUENCES: &[&[&str]] = &[
    &["ea games"],
    &["epic games"],
    &["gog games"],
    &["program files", "epic games"],
    &["riot games", "league of legends"],
    &["riot games", "legends of runeterra"],
    &["riot games", "valorant"],
    &["steam library", "steamapps", "common"],
    &["steamapps", "common"],
    &["steamlibrary", "steamapps", "common"],
    &["ubisoft game launcher", "games"],
    &["wargaming.net", "games"],
    &["xboxgames"],
];
pub const BLIZZARD_GAME_ROOTS: &[&str] = &[
    "diablo iii",
    "diablo iv",
    "hearthstone",
    "heroes of the storm",
    "overwatch",
    "overwatch 2",
    "starcraft",
    "starcraft ii",
    "warcraft iii",
    "world of warcraft",
];
pub const CACHE_SEGMENTS: &[&str] = &[
    "cache",
    "caches",
    "code cache",
    "crashdumps",
    "gpu cache",
    "log",
    "logs",
    "nv_cache",
    "shader-cache",
    "shadercache",
    "temp",
    "tmp",
];
pub const DEVELOPMENT_SEGMENTS: &[&str] = &[
    ".cargo",
    ".git",
    ".gradle",
    ".m2",
    ".nuget",
    ".venv",
    "__pycache__",
    "build",
    "dist",
    "node_modules",
    "target",
    "venv",
];
pub const USER_FOLDER_SEGMENTS: &[&str] = &[
    "desktop",
    "documents",
    "downloads",
    "music",
    "onedrive",
    "pictures",
    "videos",
];
pub const MEDIA_EXTENSIONS: &[&str] = &[
    ".ai", ".avi", ".flac", ".gif", ".jpeg", ".jpg", ".mkv", ".mov", ".mp3", ".mp4", ".png",
    ".psd", ".wav", ".webm", ".webp",
];
pub const DOCUMENT_EXTENSIONS: &[&str] = &[
    ".csv", ".doc", ".docx", ".json", ".md", ".pdf", ".ppt", ".pptx", ".txt", ".xls", ".xlsx",
    ".xml", ".yaml", ".yml",
];
pub const ARCHIVE_EXTENSIONS: &[&str] =
    &[".7z", ".bz2", ".gz", ".iso", ".rar", ".tar", ".xz", ".zip"];
pub const INSTALLER_EXTENSIONS: &[&str] = &[".appx", ".msi", ".msix"];
pub const PROGRAM_EXTENSIONS: &[&str] = &[".bat", ".cmd", ".dll", ".exe", ".ps1", ".sys"];
pub fn tr(k: &str, j: bool) -> &str {
    match k {
        "title" => {
            if j {
                "ディスクマネージャー"
            } else {
                "Disk Manager"
            }
        }
        "path" => {
            if j {
                "パス"
            } else {
                "Path"
            }
        }
        "browse" => {
            if j {
                "参照"
            } else {
                "Browse"
            }
        }
        "scan" => {
            if j {
                "スキャン"
            } else {
                "Scan"
            }
        }
        "stop" => {
            if j {
                "停止"
            } else {
                "Stop"
            }
        }
        "search" => {
            if j {
                "検索"
            } else {
                "Search"
            }
        }
        "sort_by" => {
            if j {
                "並び替え"
            } else {
                "Sort by"
            }
        }
        "language" => {
            if j {
                "English"
            } else {
                "日本語"
            }
        }
        "quick_mode" => {
            if j {
                "高速モード"
            } else {
                "Quick mode"
            }
        }
        "status_ready" => {
            if j {
                "準備完了"
            } else {
                "Ready"
            }
        }
        "status_scanning" => {
            if j {
                "先にファイルを表示し、フォルダーサイズをバックグラウンドで計算中..."
            } else {
                "Scanning files first, folder sizes in background..."
            }
        }
        "status_stopped" => {
            if j {
                "停止しました"
            } else {
                "Stopped"
            }
        }
        "status_done" => {
            if j {
                "完了"
            } else {
                "Done"
            }
        }
        "name" => {
            if j {
                "名前"
            } else {
                "Name"
            }
        }
        "type" => {
            if j {
                "種類"
            } else {
                "Type"
            }
        }
        "size" => {
            if j {
                "サイズ"
            } else {
                "Size"
            }
        }
        "modified" => {
            if j {
                "更新日"
            } else {
                "Modified"
            }
        }
        "category" => {
            if j {
                "カテゴリ"
            } else {
                "Category"
            }
        }
        "full_path" => {
            if j {
                "フルパス"
            } else {
                "Full path"
            }
        }
        "file" => {
            if j {
                "ファイル"
            } else {
                "File"
            }
        }
        "folder" => {
            if j {
                "フォルダー"
            } else {
                "Folder"
            }
        }
        "calculating" => {
            if j {
                "計算中..."
            } else {
                "calculating..."
            }
        }
        "error_path" => {
            if j {
                "パスが存在しません。"
            } else {
                "Path does not exist."
            }
        }
        "select_folder" => {
            if j {
                "フォルダーを選択"
            } else {
                "Select folder"
            }
        }
        "all_disk_hint" => {
            if j {
                "ディスク全体をスキャンするには C:/ などのドライブ直下を指定してください。"
            } else {
                "Use C:/ or another drive root to scan a whole disk."
            }
        }
        "system" => {
            if j {
                "システム"
            } else {
                "System"
            }
        }
        "launcher" => {
            if j {
                "ランチャー"
            } else {
                "Launcher"
            }
        }
        "game" => {
            if j {
                "ゲーム"
            } else {
                "Game"
            }
        }
        "cache" => {
            if j {
                "キャッシュ / 一時ファイル"
            } else {
                "Cache / temporary"
            }
        }
        "user_files" => {
            if j {
                "ユーザーファイル"
            } else {
                "User files"
            }
        }
        "app_data" => {
            if j {
                "アプリデータ"
            } else {
                "Application data"
            }
        }
        "development" => {
            if j {
                "開発"
            } else {
                "Development"
            }
        }
        "media" => {
            if j {
                "メディア"
            } else {
                "Media"
            }
        }
        "documents" => {
            if j {
                "ドキュメント"
            } else {
                "Documents"
            }
        }
        "archives" => {
            if j {
                "アーカイブ"
            } else {
                "Archives"
            }
        }
        "installers" => {
            if j {
                "インストーラー"
            } else {
                "Installers"
            }
        }
        "programs" => {
            if j {
                "プログラム / 実行ファイル"
            } else {
                "Programs / executables"
            }
        }
        "other" => {
            if j {
                "その他"
            } else {
                "Other"
            }
        }
        _ => k,
    }
}
pub const SKIP_DIR_NAMES: &[&str] = &["$recycle.bin", "system volume information", "windows.old"];
pub fn classify(s: &str) -> &'static str {
    let p: Vec<_> = s
        .split('/')
        .map(str::trim)
        .filter(|v| !v.is_empty() && !v.ends_with(':'))
        .collect();
    let first = p.first().copied().unwrap_or("");
    let second = p.get(1).copied().unwrap_or("");
    let name = p.last().copied().unwrap_or("");
    let has = |list: &[&str]| p.iter().any(|v| list.contains(v));
    let seq = |a: &[&str]| p.windows(a.len()).any(|x| x == a);
    if SYSTEM_ROOT_NAMES.contains(&first)
        || matches!(first, "program files" | "program files (x86)")
            && (SYSTEM_PROGRAM_FILES_CHILDREN.contains(&second)
                || second == "microsoft" && p.get(2).is_some_and(|x| x.starts_with("edge")))
        || first == "programdata" && SYSTEM_PROGRAMDATA_CHILDREN.contains(&second)
    {
        return "system";
    }
    let epic = seq(&["epic games", "launcher"]) || p.contains(&"epicgameslauncher");
    if !epic && (has(BLIZZARD_GAME_ROOTS) || GAME_LIBRARY_SEQUENCES.iter().any(|x| seq(x))) {
        return "game";
    }
    if epic
        || LAUNCHER_FILE_NAMES.contains(&name)
        || LAUNCHER_FOLDER_SEQUENCES.iter().any(|x| seq(x))
    {
        return "launcher";
    }
    if has(CACHE_SEGMENTS) {
        return "cache";
    }
    if has(DEVELOPMENT_SEGMENTS) {
        return "development";
    }
    let ext = name
        .rfind('.')
        .filter(|i| *i > 0)
        .map(|i| &name[i..])
        .unwrap_or("");
    if PROGRAM_EXTENSIONS.contains(&ext) {
        return "programs";
    }
    let user = has(USER_FOLDER_SEGMENTS);
    if !user && p.contains(&"appdata") {
        return "app_data";
    }
    for (list, k) in [
        (MEDIA_EXTENSIONS, "media"),
        (DOCUMENT_EXTENSIONS, "documents"),
        (ARCHIVE_EXTENSIONS, "archives"),
        (INSTALLER_EXTENSIONS, "installers"),
    ] {
        if list.contains(&ext) {
            return k;
        }
    }
    if user {
        "user_files"
    } else {
        "other"
    }
}
