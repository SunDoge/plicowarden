pub struct Page {
    pub id: &'static str,
    pub icon: &'static str,
    pub title: Msg,
    pub blocks: Vec<Block>,
    pub footer: Footer,
}

pub enum Footer {
    Hidden,
    Appearance { reset: Msg, save: Msg },
}

pub enum Block {
    Card {
        gap: u32,
        padding: u32,
        radius: u32,
        rows: Vec<Part>,
        visible: Visibility,
    },
    Inline(Part),
}

#[derive(PartialEq, Eq, Hash)]
pub enum Part {
    Heading(Msg),
    Hint(Msg),
    Body(Msg),
    Divider,
    Theme {
        label: Msg,
        preview_height: u32,
        gap: u32,
        radius: u32,
    },
    Switch(SwitchField),
    Language(Msg),

    Scale,
    DeviceSecurity,
    SecurityError,
    Browser,
    Pin,
    Biometric,
    SshTabs,
    SshAgent,
    SshHistory,
    Profile,
    Connection,
    Session,
    Overview,
    Breakdown,
    Organization,
    Product,
    BuildInfo,
    Recorder,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    SiteIcons,
    GlobalShortcuts,
    CustomTitlebar,
}

#[derive(PartialEq, Eq, Hash)]
pub enum Description {
    Text(Msg),
    Shortcuts,
}

#[derive(PartialEq, Eq, Hash)]
pub struct SwitchField {
    pub binding: Setting,
    pub label: Msg,
    pub description: Description,
    pub width: u32,
    pub height: u32,
    pub inset: u32,
    pub gap: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Reset,
    Save,
}

impl Block {
    pub fn rows(&self) -> &[Part] {
        match self {
            Self::Inline(part) => std::slice::from_ref(part),
            Self::Card { rows, .. } => rows,
        }
    }

    // Row identity follows the control across reorders, independent of its translation.
    fn anchor(&self) -> Option<&Part> {
        self.rows()
            .iter()
            .find(|part| {
                !matches!(
                    part,
                    Part::Divider | Part::Hint(_) | Part::Heading(_) | Part::Body(_)
                )
            })
            .or_else(|| self.rows().first())
    }

    pub fn key(&self) -> &Part {
        self.anchor().expect("validated nonempty block")
    }
}

// Each key needs both translations to compile. The same table backs Rust callers.
macro_rules! messages {
    ($($key:ident => $en:literal, $zh:literal;)+) => {
        $(const _: () = assert!(!$en.is_empty() && !$zh.is_empty());)+
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Msg { $($key),+ }
        impl Msg {
            pub fn text(self, chinese: bool) -> &'static str {
                match self { $(Self::$key => if chinese { $zh } else { $en }),+ }
            }
            pub fn translate(source: &str) -> Option<&'static str> {
                match source { $($en => Some($zh),)+ _ => None }
            }
        }
    };
}

messages! {
    ResetAppearance => "Reset appearance", "重置外观";
    SaveAppearance => "Save appearance", "保存外观";
    TitlebarHint => "Replace the desktop's native frame with Plicowarden's compact header. The window updates immediately; save to keep it.", "使用 Plicowarden 的紧凑标题栏替代系统窗口边框。立即生效，保存后下次启动仍然生效。";
    CustomTitlebar => "Use custom title bar", "使用自定义标题栏";
    Appearance => "Appearance", "外观";
    Security => "Security", "安全";
    SshAgent => "SSH agent", "SSH 代理";
    Account => "Account", "账户";
    Statistics => "Statistics", "统计";
    About => "About", "关于";
    Theme => "Theme", "主题";
    SiteIcons => "Show website icons", "显示网站图标";
    SiteIconsHint => "Fetches site icons from your server’s icon service. Turn off to show initials instead.", "从服务器的图标服务获取网站图标。关闭后改为显示首字母。";
    Language => "Language", "语言";
    Shortcuts => "Global shortcuts", "全局快捷键";
    ScaleHint => "Panels, rows and controls keep one compact scale across the vault, forms and settings.", "密码库、表单和设置中的面板与控件使用统一的缩放比例。";
    SshIntro => "Sign with vault SSH keys from OpenSSH and Git.", "在 OpenSSH 和 Git 中使用密码库的 SSH 密钥签名。";
    SshPolicy => "Nothing has lasting access", "没有长期授权";
    SshApproval => "Every signature is approved once. No app receives standing access, so there are no grants to end here.", "每个签名请求都需要单独批准，应用不会获得长期授权。";
    SshHistory => "Finished requests appear under History with the key, the requesting process and the outcome.", "已完成的请求会显示在历史记录中，包括密钥、请求进程和结果。";
    Privacy => "Privacy & architecture", "隐私与架构";
    PrivacyHint => "Vault decryption, local encrypted caching, and SSH private key signing stay isolated inside the background SDK worker. The UI only displays public metadata and explicit approval prompts.", "密码库解密、本地加密缓存和 SSH 私钥签名均在后台 SDK 工作线程中处理。界面仅显示签名请求的公开信息和审批提示。";
    Connection => "Connection", "连接";
    Session => "Session", "会话";
    Breakdown => "Item breakdown", "条目分布";
    Organization => "Security & organization", "安全与整理";
}

pub enum Visibility {
    Always,
    Permissions,
    Recorder,
}

fn card_when(visible: Visibility, gap: u32, rows: Vec<Part>) -> Block {
    Block::Card {
        visible,
        gap,
        padding: 14,
        radius: 12,
        rows,
    }
}
fn card(rows: Vec<Part>) -> Block {
    card_when(Visibility::Always, 8, rows)
}
fn switch(binding: Setting, label: Msg, description: Description) -> Part {
    Part::Switch(SwitchField {
        binding,
        label,
        description,
        width: 35,
        height: 20,
        inset: 2,
        gap: 4,
    })
}

pub static PAGES: std::sync::LazyLock<[Page; 6]> = std::sync::LazyLock::new(|| {
    use Block::Inline;
    use Part::*;
    use Visibility::{Always, Permissions};
    let appearance = vec![
        Inline(Theme {
            label: Msg::Theme,
            preview_height: 68,
            gap: 12,
            radius: 10,
        }),
        card_when(
            Always,
            12,
            vec![
                Language(Msg::Language),
                Divider,
                switch(
                    Setting::SiteIcons,
                    Msg::SiteIcons,
                    Description::Text(Msg::SiteIconsHint),
                ),
                Divider,
                switch(
                    Setting::GlobalShortcuts,
                    Msg::Shortcuts,
                    Description::Shortcuts,
                ),
            ],
        ),
        card_when(
            Always,
            12,
            vec![
                Scale,
                Divider,
                switch(
                    Setting::CustomTitlebar,
                    Msg::CustomTitlebar,
                    Description::Text(Msg::TitlebarHint),
                ),
            ],
        ),
        Inline(Body(Msg::ScaleHint)),
    ];
    let security = vec![
        card(vec![DeviceSecurity]),
        Inline(SecurityError),
        Inline(Browser),
        Inline(Pin),
        Inline(Biometric),
    ];
    let ssh = vec![
        Inline(Body(Msg::SshIntro)),
        Inline(SshTabs),
        card_when(Permissions, 8, vec![SshAgent]),
        card_when(
            Permissions,
            6,
            vec![
                Heading(Msg::SshPolicy),
                Hint(Msg::SshApproval),
                Hint(Msg::SshHistory),
            ],
        ),
        Inline(SshHistory),
    ];
    let account = vec![
        card_when(Always, 14, vec![Profile]),
        card(vec![Heading(Msg::Connection), Connection]),
        card(vec![Heading(Msg::Session), Session]),
    ];
    let statistics = vec![
        Inline(Overview),
        card(vec![Heading(Msg::Breakdown), Breakdown]),
        card(vec![Heading(Msg::Organization), Organization]),
    ];
    let about = vec![
        card(vec![Product]),
        card(vec![BuildInfo]),
        card_when(Visibility::Recorder, 8, vec![Part::Recorder]),
        card_when(
            Always,
            6,
            vec![Heading(Msg::Privacy), Hint(Msg::PrivacyHint)],
        ),
    ];
    let actions = Footer::Appearance {
        reset: Msg::ResetAppearance,
        save: Msg::SaveAppearance,
    };
    [
        Page {
            id: "appearance",
            icon: "sliders",
            title: Msg::Appearance,
            blocks: appearance,
            footer: actions,
        },
        Page {
            id: "security",
            icon: "shield",
            title: Msg::Security,
            blocks: security,
            footer: Footer::Hidden,
        },
        Page {
            id: "ssh",
            icon: "terminal",
            title: Msg::SshAgent,
            blocks: ssh,
            footer: Footer::Hidden,
        },
        Page {
            id: "account",
            icon: "person",
            title: Msg::Account,
            blocks: account,
            footer: Footer::Hidden,
        },
        Page {
            id: "stats",
            icon: "grid",
            title: Msg::Statistics,
            blocks: statistics,
            footer: Footer::Hidden,
        },
        Page {
            id: "about",
            icon: "globe",
            title: Msg::About,
            blocks: about,
            footer: Footer::Hidden,
        },
    ]
});
