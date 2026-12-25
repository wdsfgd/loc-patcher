#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En = 0,
    Id = 1,
    ZhCn = 2,
}

impl Lang {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Lang::Id,
            2 => Lang::ZhCn,
            _ => Lang::En,
        }
    }
}

pub struct UiStrings {
    pub subtitle: &'static str,
    pub folder_label: &'static str,
    pub browse: &'static str,
    pub install: &'static str,
    pub edit: &'static str,
    pub restore: &'static str,
    pub about: &'static str,
    pub about_title: &'static str,
    pub close: &'static str,
    pub status_label: &'static str,
    pub ready: &'static str,
    pub working_install: &'static str,
    pub working_restore: &'static str,
    pub err_no_folder: &'static str,
    pub err_invalid_folder: &'static str,
    pub ok_installed_embedded: &'static str,
    pub ok_installed_custom: &'static str,
    pub ok_restored: &'static str,
    pub err_no_backup: &'static str,
    pub ok_opened_editor: &'static str,
    pub err_prefix: &'static str,
}

pub fn strings(lang: Lang) -> &'static UiStrings {
    match lang {
        Lang::En => &EN,
        Lang::Id => &ID,
        Lang::ZhCn => &ZH_CN,
    }
}

static EN: UiStrings = UiStrings {
    subtitle: "Indonesian Translation Patcher",
    folder_label: "Game Folder",
    browse: "Browse...",
    install: "Install Patch",
    edit: "Edit Translation",
    restore: "Restore",
    about: "About",
    about_title: "About",
    close: "Close",
    status_label: "Status",
    ready: "Ready. Select your game folder to install the Indonesian translation.",
    working_install: "Installing patch (decompressing & repacking game archive)... Please wait.",
    working_restore: "Restoring original game file from backup... Please wait.",
    err_no_folder: "Please select a valid game folder first.",
    err_invalid_folder: "Target game file not found in the selected folder.",
    ok_installed_embedded: "Indonesian patch installed (built-in translation)!",
    ok_installed_custom: "Indonesian patch installed (custom JSON file)!",
    ok_restored: "Original game file restored from backup.",
    err_no_backup: "Backup file (.bak) not found. Nothing to restore.",
    ok_opened_editor: "Opened translation file in editor. Save it, then click Install Patch.",
    err_prefix: "Error: ",
};

static ID: UiStrings = UiStrings {
    subtitle: "Pemasang Terjemahan Bahasa Indonesia",
    folder_label: "Folder Game",
    browse: "Pilih...",
    install: "Pasang Patch",
    edit: "Edit Translasi",
    restore: "Pulihkan Asli",
    about: "Tentang",
    about_title: "Tentang Pembuat",
    close: "Tutup",
    status_label: "Status",
    ready: "Siap. Pilih folder game untuk memasang terjemahan Bahasa Indonesia.",
    working_install: "Sedang memasang patch (memproses arsip game)... Mohon tunggu.",
    working_restore: "Sedang memulihkan file asli game dari backup... Mohon tunggu.",
    err_no_folder: "Pilih folder game yang valid terlebih dahulu.",
    err_invalid_folder: "File target game tidak ditemukan di folder tersebut.",
    ok_installed_embedded: "Patch Bahasa Indonesia berhasil dipasang (bawaan)!",
    ok_installed_custom: "Patch Bahasa Indonesia berhasil dipasang (JSON kustom)!",
    ok_restored: "File asli game berhasil dipulihkan dari backup.",
    err_no_backup: "File backup (.bak) tidak ditemukan.",
    ok_opened_editor: "File translasi dibuka di editor. Setelah edit & simpan, klik Pasang Patch.",
    err_prefix: "Galat: ",
};

static ZH_CN: UiStrings = UiStrings {
    subtitle: "印尼语翻译补丁工具",
    folder_label: "游戏目录",
    browse: "浏览...",
    install: "安装补丁",
    edit: "编辑翻译",
    restore: "还原原版",
    about: "关于",
    about_title: "关于作者",
    close: "关闭",
    status_label: "状态",
    ready: "就绪。选择游戏目录以安装印尼语翻译补丁。",
    working_install: "正在安装补丁（正在处理游戏归档文件）... 请稍候。",
    working_restore: "正在从备份还原游戏原版文件... 请稍候。",
    err_no_folder: "请先选择有效的游戏目录。",
    err_invalid_folder: "在所选目录中未找到目标游戏文件。",
    ok_installed_embedded: "印尼语补丁安装成功（内置翻译）！",
    ok_installed_custom: "印尼语补丁安装成功（自定义 JSON）！",
    ok_restored: "已从备份还原游戏原版文件。",
    err_no_backup: "未找到备份文件 (.bak)，无法还原。",
    ok_opened_editor: "已在编辑器中打开翻译文件。保存后点击“安装补丁”即可生效。",
    err_prefix: "错误：",
};
