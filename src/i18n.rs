use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    English,
    Chinese,
}
impl Language {
    pub fn resolved(self) -> Self {
        static SYSTEM: std::sync::LazyLock<Language> = std::sync::LazyLock::new(|| {
            if sys_locale::get_locale().is_some_and(|tag| {
                tag.split(['-', '_'])
                    .next()
                    .is_some_and(|lang| lang.eq_ignore_ascii_case("zh"))
            }) {
                Language::Chinese
            } else {
                Language::English
            }
        });
        if self == Self::System { *SYSTEM } else { self }
    }
}
// Only translate application messages at their declaration sites. Never pass
// vault names, usernames, folder paths, form values or generated secrets here.
impl Language {
    pub(crate) fn message(self, source: &str) -> &str {
        if self.resolved() != Self::Chinese {
            return source;
        }
        match source {
            "2FA codes" => "两步验证码",
            "1 passkey" => "1 个通行密钥",
            "2 files" => "2 个文件",
            "API URL" => "API 地址",
            "About" => "关于",
            "About Plicowarden" => "关于 Plicowarden",
            "Account" => "账户",
            "Account name unavailable" => "账户名不可用",
            "Accounts" => "账户",
            "Active items" => "使用中的条目",
            "Add a note" => "添加备注",
            "Add account" => "添加账户",
            "Add an account to unlock it without signing in again." => {
                "添加账户后，下次可直接解锁。"
            }
            "Add custom field" => "添加自定义字段",
            "Add file…" => "添加文件…",
            "Add item" => "添加条目",
            "Add to favorites" => "添加到收藏",
            "Address" => "地址",
            "Address line 2" => "地址第二行",
            "Address line 3" => "地址第三行",
            "Adjust your search or choose another category to inspect an item." => {
                "请调整搜索条件或选择其他分类查看条目。"
            }
            "Agent enabled" => "代理已启用",
            "Agent off" => "代理已停用",
            "All" => "全部",
            "All Items" => "所有条目",
            "All results" => "全部结果",
            "Allow SSH signature once" => "仅允许本次 SSH 签名",
            "Allow one SSH signature?" => "允许本次 SSH 签名？",
            "Allowed" => "已允许",
            "Answering…" => "正在回复…",
            "Appearance" => "外观",
            "Applies to this device." => "仅对此设备生效。",
            "Approval notifications" => "审批通知",
            "Approve" => "批准",
            "Approve only if this phrase matches the one on the other device." => {
                "请核对另一台设备上的指纹短语，完全一致后再批准。"
            }
            "Archive" => "归档",
            "Archive item" => "归档条目",
            "Archive selected" => "归档所选条目",
            "Archived items" => "已归档条目",
            "Are you trying to sign in?" => "是你在尝试登录吗？",
            "Asked" => "请求时间",
            "Attachments" => "附件",
            "Authenticator key" => "验证器密钥",
            "Auto-lock after" => "自动锁定时间",
            "Available" => "已设置",
            "Avoid ambiguous characters" => "排除易混淆字符",
            "Back" => "返回",
            "Backup password" => "备份密码",
            "Before enabling Touch ID, sign Plicowarden.app yourself with an Apple signing identity and a matching macOS provisioning profile that authorizes Keychain access." => {
                "启用 Touch ID 前，请使用 Apple 签名身份和允许访问钥匙串的配套 macOS 描述文件自行签名 Plicowarden.app。"
            }
            "Bitwarden password-protected JSON" => "Bitwarden 密码保护的 JSON",
            "Boolean" => "布尔值",
            "Browse demo vault" => "浏览示例密码库",
            "Build & runtime" => "构建与运行环境",
            "Bulk selection" => "批量选择",
            "CARDHOLDER" => "持卡人",
            "COMMANDS" => "命令",
            "Cached vault" => "离线密码库",
            "Cancel" => "取消",
            "Cancel bulk action" => "取消批量操作",
            "Cancel editing" => "取消编辑",
            "Cancel move" => "取消移动",
            "Cancel sign-in" => "取消登录",
            "Capitalize words" => "单词首字母大写",
            "Card" => "银行卡",
            "Card brand" => "卡组织",
            "Card number" => "卡号",
            "Cardholder" => "持卡人",
            "Cards" => "银行卡",
            "Change PIN…" => "更改 PIN…",
            "Change server" => "更改服务器",
            "Change the server from the lock screen." => "可在锁定界面更改服务器。",
            "Changes are encrypted before they leave this device." => {
                "更改会先在本机加密，再发送到服务器。"
            }
            "Check again" => "重新检查",
            "Check for breaches" => "检查密码泄露",
            "Check online" => "在线检查",
            "Check the fingerprint phrase on your other device, then approve the request there." => {
                "请在另一台设备上核对指纹短语，再批准登录请求。"
            }
            "Check whether the site supports HTTPS before updating the saved address." => {
                "更新保存的网址前，请先确认网站支持 HTTPS。"
            }
            "Checked on this device" => "已在本机检查",
            "Checking logins and cards on this device…" => "正在本机检查登录信息和银行卡…",
            "Checking…" => "正在检查…",
            "Checks cover active logins and cards. Protected and unreadable items are skipped." => {
                "检查范围包括使用中的登录信息和银行卡。跳过受保护及无法读取的条目。"
            }
            "Require master password on restart" => "重启应用后需要主密码",
            "Set up a new PIN each time you quit and reopen the app." => {
                "退出应用后 PIN 会失效，下次打开需要重新设置。"
            }
            "Anyone with a copy of the local database can guess a short PIN offline, without the five-attempt limit." => {
                "拿到本地数据库副本的人可以离线猜测短 PIN，不受 5 次错误限制。"
            }
            "PIN stays enabled after restart. Five incorrect attempts disable it." => {
                "重启应用后仍可用 PIN 解锁。连续输错 5 次后停用。"
            }
            "Choose whether to allow PIN unlock after restarting the app." => {
                "设置时可选择重启应用后是否仍可用 PIN 解锁。"
            }
            "PIN enabled across restarts." => "已启用 PIN，重启应用后仍然有效。",
            "PIN enabled until you quit Plicowarden." => "已启用 PIN，退出应用后失效。",
            "PIN disabled." => "已停用 PIN。",
            "Choose a file in the system dialog." => "请在系统对话框中选择文件。",
            "Choose a file up to 10 MiB. Importing the same file twice creates duplicates." => {
                "文件最大 10 MiB。重复导入同一文件会产生重复条目。"
            }
            "Choose a file when you create the Send. Maximum size 64 MiB." => {
                "创建分享时选择文件，最大 64 MiB。"
            }
            "Choose a new filename; existing files will not be overwritten." => {
                "请选择新的文件名。不会覆盖已有文件。"
            }
            "Choose a server" => "选择服务器",
            "Choose at least one character set." => "至少选择一种字符。",
            "Choose file and create…" => "选择文件并创建…",
            "Choose file and import" => "选择文件并导入",
            "City" => "城市",
            "Clear clipboard after" => "自动清除剪贴板",
            "Clear filter" => "清除筛选",
            "Clear history" => "清除历史记录",
            "Clear read" => "清除已读",
            "Clear search" => "清除搜索",
            "Clear selection" => "清除选择",
            "Clipboard expiry leaves newer clipboard content untouched." => {
                "自动清除时将保留之后复制的新内容。"
            }
            "Clone" => "创建副本",
            "Close Flight Recorder" => "关闭诊断记录器",
            "Close import / export" => "关闭导入 / 导出",
            "Close notifications" => "关闭通知",
            "Close settings" => "关闭设置",
            "Close sync progress" => "关闭同步进度",
            "Close window" => "关闭窗口",
            "Company" => "公司",
            "Complete the Touch ID prompt." => "请完成 Touch ID 验证。",
            "Computed locally from your unlocked vault metadata." => {
                "在本机根据已解锁密码库的元数据计算。"
            }
            "Confirm" => "确认",
            "Confirm PIN" => "确认 PIN",
            "Confirm bulk action" => "确认批量操作",
            "Confirm export password" => "确认导出密码",
            "Confirm master password" => "确认主密码",
            "Confirm plaintext export" => "确认明文导出",
            "Confirm the master password for this account." => "确认此账户的主密码。",
            "Confirming…" => "正在确认…",
            "Connect account" => "连接账户",
            "Connect to server instead" => "改为连接服务器",
            "Connect your account before importing or exporting your vault." => {
                "连接账户后可导入或导出密码库。"
            }
            "Connect your account to enable SSH agent." => "连接账户后可启用 SSH 代理。",
            "Connect your account to update selected items." => "连接账户后可更新所选条目。",
            "Connection" => "连接",
            "Connection progress" => "连接进度",
            "Continue" => "继续",
            "Copied" => "已复制",
            "Copied." => "已复制。",
            "Copy" => "复制",
            "Copy card number" => "复制卡号",
            "Copy code" => "复制验证码",
            "Copy email" => "复制邮箱",
            "Copy error" => "复制错误信息",
            "Copy fingerprint" => "复制指纹",
            "Copy generated password" => "复制生成的密码",
            "Copy generated value" => "复制生成结果",
            "Copy history value" => "复制历史记录",
            "Copy item ID" => "复制条目 ID",
            "Copy link" => "复制链接",
            "Copy notes" => "复制备注",
            "Copy password" => "复制密码",
            "Copy previous password" => "复制旧密码",
            "Copy public key" => "复制公钥",
            "Copy repository URL" => "复制仓库网址",
            "Copy selected password" => "复制所选密码",
            "Copy selected username" => "复制所选用户名",
            "Copy selected verification code" => "复制所选验证码",
            "Copy server URL" => "复制服务器网址",
            "Copy socket path" => "复制套接字路径",
            "Copy username" => "复制用户名",
            "Copy verification code" => "复制验证码",
            "Copy website" => "复制网站",
            "Could not check Pwned Passwords. Try again later." => {
                "无法查询 Pwned Passwords，请稍后重试。"
            }
            "Could not generate a value." => "无法生成结果。",
            "Country" => "国家或地区",
            "Create Send" => "创建分享",
            "Create folder" => "创建文件夹",
            "Create your first item. It is encrypted before it leaves this device." => {
                "创建第一个条目。数据会先在本机加密，再发送到服务器。"
            }
            "Ctrl+Shift+K  Search · Ctrl+Shift+L  Lock" => {
                "Ctrl+Shift+K  搜索 · Ctrl+Shift+L  锁定"
            }
            "Current" => "当前账户",
            "Custom field" => "自定义字段",
            "Custom fields" => "自定义字段",
            "Custom service endpoints" => "自定义服务端点",
            "Dark" => "深色",
            "Database password" => "数据库密码",
            "Defaults restored. Save to keep them." => "已恢复默认设置，保存后下次启动仍然生效。",
            "Delete Send" => "删除分享",
            "Delete after" => "自动删除时间",
            "Delete attachment" => "删除附件",
            "Delete attachment permanently" => "永久删除附件",
            "Delete folder" => "删除文件夹",
            "Delete permanently" => "永久删除",
            "Delete permanently…" => "永久删除…",
            "Delete selected permanently" => "永久删除所选条目",
            "Delete this Send permanently? Anyone with the link will lose access." => {
                "永久删除此分享？所有持有链接的人都将失去访问权限。"
            }
            "Demo results" => "示例结果",
            "Demo vault" => "示例密码库",
            "Demonstration code" => "示例验证码",
            "Denied" => "已拒绝",
            "Deny" => "拒绝",
            "Deny SSH signature" => "拒绝 SSH 签名",
            "Destination folder" => "目标文件夹",
            "Device" => "设备",
            "Disable PIN" => "停用 PIN",
            "Disable SSH agent" => "停用 SSH 代理",
            "Disable this Send" => "停用此分享",
            "Discard recording" => "丢弃记录",
            "Dismiss notifications" => "关闭通知",
            "Done" => "完成",
            "Done selecting" => "完成选择",
            "Download…" => "下载…",
            "Duplicate item" => "复制条目",
            "EXPIRES" => "有效期",
            "Edit" => "编辑",
            "Edit Send" => "编辑分享",
            "Edit item" => "编辑条目",
            "Email" => "邮箱",
            "Email address" => "电子邮箱",
            "Enable SSH agent" => "启用 SSH 代理",
            "Enable the agent to let local tools ask this vault to sign." => {
                "启用代理后，本地工具可向此密码库请求签名。"
            }
            "Enabled for this account on this device." => "此账户已在本机启用。",
            "Enabling…" => "正在启用…",
            "Encrypted vault" => "加密密码库",
            "Enter PIN" => "输入 PIN",
            "Enter a password" => "输入密码",
            "Enter a separator of 1–8 characters." => "请输入 1–8 个字符作为分隔符。",
            "Enter valid website password rules." => "请输入有效的网站密码规则。",
            "Enter your master password to continue with this protected item." => {
                "输入主密码以继续操作此受保护条目。"
            }
            "Enter your master password to save an unencrypted copy of your personal vault." => {
                "输入主密码以保存个人密码库的未加密副本。"
            }
            "Errors and device signing requests appear here." => "错误和设备签名请求将显示在这里。",
            "Every login," => "所有登录信息，",
            "Every signature is approved once. No app receives standing access, so there are no grants to end here." => {
                "每个签名请求都需要单独批准，应用不会获得长期授权。"
            }
            "Excellent" => "非常强",
            "Expire after" => "到期时间",
            "Expires" => "到期时间",
            "Expires on quit or after 5 consecutive incorrect attempts." => {
                "退出应用或连续输错 5 次后失效。"
            }
            "Expiring cards" => "即将到期的银行卡",
            "Expiry month" => "到期月份",
            "Expiry year" => "到期年份",
            "Export" => "导出",
            "Export format" => "导出格式",
            "Export password" => "导出密码",
            "Export personal vault" => "导出个人密码库",
            "Export vault to file" => "导出到文件",
            "Export without encryption" => "不加密导出",
            "Failed" => "失败",
            "Fair" => "一般",
            "Favorite" => "收藏",
            "Favorite selected" => "收藏所选条目",
            "Favorites" => "收藏夹",
            "Fetches site icons from your server’s icon service. Turn off to show initials instead." => {
                "从服务器的图标服务获取网站图标。关闭后改为显示首字母。"
            }
            "Field name" => "字段名",
            "Field type" => "字段类型",
            "Field value" => "字段值",
            "Fields" => "字段",
            "File" => "文件",
            "Filter codes…" => "筛选验证码…",
            "Filter items…" => "筛选条目…",
            "Filter one-time codes" => "筛选一次性验证码",
            "Fingerprint" => "指纹",
            "Fingerprint phrase" => "指纹短语",
            "Finished requests appear under History with the key, the requesting process and the outcome." => {
                "已完成的请求会显示在历史记录中，包括密钥、请求进程和结果。"
            }
            "First name" => "名",
            "Flight Recorder" => "诊断记录器",
            "Folder" => "文件夹",
            "Folder name" => "文件夹名称",
            "Folders" => "文件夹",
            "Forget" => "忘记账户",
            "Generate a strong password" => "生成强密码",
            "Generate a value to see it here." => "生成后，结果将显示在这里。",
            "Generate current code" => "生成当前验证码",
            "Generate passphrase" => "生成口令短语",
            "Generate password" => "生成密码",
            "Generate username" => "生成用户名",
            "Generated on this device using the operating system’s cryptographic random source." => {
                "通过操作系统的安全随机数生成器在本机生成。"
            }
            "Generated passphrase" => "生成的口令短语",
            "Generated password" => "生成的密码",
            "Generated username" => "生成的用户名",
            "Generator" => "生成器",
            "Global shortcuts" => "全局快捷键",
            "HTTP websites" => "HTTP 网站",
            "Have I Been Pwned will receive your IP address and the first five characters of this password’s SHA-1 hash. Matching happens locally." => {
                "Have I Been Pwned 将收到你的 IP 地址及此密码 SHA-1 哈希值的前五个字符。完整匹配在本机进行。"
            }
            "Hidden" => "隐藏",
            "Hide" => "隐藏",
            "Hide card number" => "隐藏卡号",
            "Hide item ID" => "隐藏条目 ID",
            "Hide item IDs" => "隐藏条目 ID",
            "Hide master password" => "隐藏主密码",
            "Hide my email address" => "隐藏我的邮箱",
            "Hide password" => "隐藏密码",
            "Hide password history" => "隐藏密码历史",
            "Hide progress" => "隐藏进度",
            "Hide text by default" => "默认隐藏文本",
            "History" => "历史记录",
            "IP address" => "IP 地址",
            "ITEMS" => "条目",
            "Icons URL" => "图标服务地址",
            "Identities" => "身份信息",
            "Identity" => "身份信息",
            "Identity URL" => "身份服务地址",
            "Import" => "导入",
            "Import / Export" => "导入 / 导出",
            "Import format" => "导入格式",
            "Import into my personal vault" => "导入我的个人密码库",
            "Import into personal vault" => "导入个人密码库",
            "In Trash" => "在回收站中",
            "In progress" => "进行中",
            "Include a number" => "包含一个数字",
            "Include symbols" => "包含符号",
            "Increase the password length or reduce the minimum counts." => {
                "请增加密码长度或降低字符数量下限。"
            }
            "Independently selected EFF diceware words" => "从 EFF 词表中独立随机选词",
            "Interface zoom" => "界面缩放",
            "Item" => "条目",
            "Item ID" => "条目 ID",
            "Item breakdown" => "条目分布",
            "Item name" => "条目名称",
            "Item type" => "条目类型",
            "Items" => "条目",
            "Items in Trash" => "回收站条目",
            "Items will remain in your vault without this folder." => {
                "条目将保留在密码库中，不再属于此文件夹。"
            }
            "JSON (unencrypted)" => "JSON（未加密）",
            "JSON preserves supported item types and folders. Organization items, trash and attachment files are excluded." => {
                "JSON 保留支持的条目类型和文件夹，不包含组织条目、回收站及附件文件。"
            }
            "Just now" => "刚刚",
            "Keep current date" => "保留当前日期",
            "Keep running when closed" => "关闭窗口后继续运行",
            "Key file path" => "密钥文件路径",
            "Key file path (optional)" => "密钥文件路径（可选）",
            "Language" => "语言",
            "Last 200 signing requests. Key listings and signatures are not recorded." => {
                "最近 200 次签名请求。不记录密钥列表和签名内容。"
            }
            "Last name" => "姓",
            "Last sync" => "上次同步",
            "License" => "许可证",
            "License number" => "驾照号码",
            "Light" => "浅色",
            "Linked field" => "关联字段",
            "Live verification codes generated locally on this device." => "验证码在本机实时生成。",
            "Load" => "加载",
            "Loading Sends…" => "正在加载分享…",
            "Loading details" => "正在加载详情",
            "Loading fields" => "正在加载字段",
            "Local process" => "本地进程",
            "Location" => "位置",
            "Lock Plicowarden" => "锁定 Plicowarden",
            "Lock vault" => "锁定密码库",
            "Log in with another device" => "使用其他设备登录",
            "Logging in…" => "正在登录…",
            "Login" => "登录信息",
            "Logins" => "登录信息",
            "Lowercase" => "小写字母",
            "Manage accounts" => "管理账户",
            "Manage folders" => "管理文件夹",
            "Master password" => "主密码",
            "Maximize or restore window" => "最大化或还原窗口",
            "Maximum views" => "最多查看次数",
            "Maximum views (blank for unlimited)" => "最多查看次数（留空则不限）",
            "Middle name" => "中间名",
            "Minimize after copying" => "复制后最小化",
            "Minimize window" => "最小化窗口",
            "Minimum numbers" => "最少数字个数",
            "Minimum symbols" => "最少符号个数",
            "Move" => "移动",
            "Move selected items" => "移动所选条目",
            "Move selected to folder" => "将所选条目移动到文件夹",
            "Move to folder" => "移动到文件夹",
            "Move to folder…" => "移动到文件夹…",
            "Move to trash" => "移至回收站",
            "Move to trash…" => "移至回收站…",
            "Move window" => "移动窗口",
            "My vault" => "我的密码库",
            "My workspace" => "我的工作区",
            "Name" => "名称",
            "New PIN" => "新 PIN",
            "New file" => "新建文件",
            "New file Send" => "新建文件分享",
            "New folder" => "新建文件夹",
            "New folder name" => "新文件夹名称",
            "New item" => "新建条目",
            "New password (leave blank to keep access settings)" => "新密码（留空以保留访问设置）",
            "New text" => "新建文本",
            "New text Send" => "新建文本分享",
            "Next" => "下一页",
            "No" => "否",
            "No SSH requests yet" => "暂无 SSH 请求",
            "No Sends yet" => "暂无分享",
            "No expiration" => "永不过期",
            "No folder" => "无文件夹",
            "No item selected" => "未选择条目",
            "No login items" => "无登录信息",
            "No match in Pwned Passwords." => "Pwned Passwords 中没有匹配记录。",
            "No matches" => "无匹配结果",
            "No matches in checked items" => "已检查的条目中没有匹配结果",
            "No matching Sends" => "未找到匹配的分享",
            "No matching codes" => "未找到匹配的验证码",
            "No matching items" => "没有匹配的条目",
            "No matching requests" => "没有匹配的请求",
            "No notifications" => "暂无通知",
            "No one-time codes yet" => "暂无一次性验证码",
            "No requests" => "无请求",
            "No saved accounts" => "暂无已保存的账户",
            "No website" => "无网站",
            "Not allowed" => "未允许",
            "Not configured" => "未配置",
            "Not yet" => "暂无",
            "Notes" => "备注",
            "Nothing has lasting access" => "没有长期授权",
            "Nothing saved in this category yet." => "此分类暂无条目。",
            "Notifications" => "通知",
            "Numbers" => "数字",
            "One-time Codes" => "一次性验证码",
            "One-time code" => "一次性验证码",
            "One-time codes, one click away" => "一键获取一次性验证码",
            "Open" => "打开",
            "Open Plicowarden" => "打开 Plicowarden",
            "Open item" => "打开条目",
            "OpenSSH private key" => "OpenSSH 私钥",
            "Opening…" => "正在打开…",
            "Optional override" => "可选，自定义地址",
            "Optional password" => "可选密码",
            "Options" => "选项",
            "Organize your personal vault. Folder names are encrypted." => {
                "整理个人密码库。文件夹名称也会加密。"
            }
            "Other" => "其他",
            "PIN unlock" => "PIN 解锁",
            "PINs do not match." => "两次输入的 PIN 不一致。",
            "Panels, rows and controls keep one compact scale across the vault, forms and settings." => {
                "密码库、表单和设置中的面板与控件使用统一的缩放比例。"
            }
            "Passkey" => "通行密钥",
            "Passkeys" => "通行密钥",
            "Passkeys configured" => "已配置的通行密钥",
            "Passphrase" => "口令短语",
            "Passport number" => "护照号码",
            "Password" => "密码",
            "Password length" => "密码长度",
            "Password rules" => "密码规则",
            "Password-protected JSON" => "密码保护的 JSON",
            "Passwords and passkeys, filled in anywhere" => "集中管理密码和通行密钥",
            "Paste an HTML passwordrules value to override the manual options." => {
                "粘贴 HTML 的 passwordrules 属性值以替代手动设置。"
            }
            "Paused" => "已暂停",
            "Pending" => "等待中",
            "Permanently delete" => "永久删除",
            "Permissions" => "权限",
            "Personal vault" => "个人密码库",
            "Phone" => "电话",
            "Pinned for quick access" => "已固定，方便快速访问",
            "Platform" => "平台",
            "Possible duplicates" => "可能重复的条目",
            "Postal code" => "邮政编码",
            "Previous" => "上一页",
            "Privacy & architecture" => "隐私与架构",
            "Private key" => "私钥",
            "Private keys stay in the unlocked vault. Locking or disabling the agent denies any request still waiting." => {
                "私钥保留在已解锁的密码库中。锁定或停用代理会拒绝所有待处理请求。"
            }
            "Public key" => "公钥",
            "Quit Plicowarden" => "退出 Plicowarden",
            "Random username · availability is not checked · not a password" => {
                "随机用户名，仅作标识，不检查可用性，请勿用作密码"
            }
            "Recent generated values stay in memory until you lock or close the app." => {
                "生成结果只保留在内存中，锁定密码库或退出时清除。"
            }
            "Record up to 10 minutes of app and connection diagnostics. Save a copy to share it, or discard it here. Passwords and vault contents are excluded." => {
                "最多记录 10 分钟的应用与连接诊断信息。可以另存并分享，也可以直接丢弃。记录不含密码和密码库内容。"
            }
            "Recovery codes are in the “Account recovery” note." => {
                "恢复代码保存在“账户恢复”笔记中。"
            }
            "Refresh Sends" => "刷新分享",
            "Refresh code" => "刷新验证码",
            "Region" => "区域",
            "Remove field" => "移除字段",
            "Remove from favorites" => "取消收藏",
            "Rename" => "重命名",
            "Replace predictable passwords with a generated password or passphrase." => {
                "请用生成器创建的密码或口令短语替换容易猜测的密码。"
            }
            "Replace the desktop's native frame with Plicowarden's compact header. The window updates immediately; save to keep it." => {
                "使用 Plicowarden 的紧凑标题栏替代系统窗口边框。立即生效，保存后下次启动仍然生效。"
            }
            "Repository" => "代码仓库",
            "Require master password to open or change this item" => {
                "打开或更改此条目时要求输入主密码"
            }
            "Reset" => "重置",
            "Reset appearance" => "重置外观",
            "Restore" => "恢复",
            "Restore item" => "恢复条目",
            "Restore selected" => "恢复所选条目",
            "Reused passwords" => "重复使用的密码",
            "Reverse sort" => "反向排序",
            "Review" => "查看",
            "Review logins with the same username and website before removing any copies." => {
                "删除重复条目前，请核对用户名和网站相同的登录信息。"
            }
            "Run a new check to see current results." => "请重新检查以查看最新结果。",
            "SSH Keys" => "SSH 密钥",
            "SSH agent" => "SSH 代理",
            "SSH agent is unavailable on this platform." => "此平台不支持 SSH 代理。",
            "Local client PID" => "本地客户端 PID",
            "Windows OpenSSH named pipe" => "Windows OpenSSH 命名管道",
            "Copy pipe path" => "复制管道路径",
            "Use Windows OpenSSH. Run ssh-add -L in PowerShell to list public keys." => {
                "请使用 Windows 自带的 OpenSSH。在 PowerShell 中运行 ssh-add -L 查看公钥。"
            }
            "Windows OpenSSH shares one pipe. Stop any other SSH agent before enabling this one." => {
                "Windows OpenSSH 共用一个命名管道。启用前，请先停止其他 SSH 代理。"
            }
            "Cannot claim the SSH pipe. Check the OpenSSH Authentication Agent service or another SSH agent." => {
                "无法使用 SSH 管道。请检查 OpenSSH Authentication Agent 服务或其他 SSH 代理是否占用了管道。"
            }
            "Could not create a private Windows SSH agent pipe." => {
                "无法创建当前登录会话专用的 SSH 代理管道。"
            }
            "Local tools can ask this vault to sign. Each request waits for your decision for 30 seconds." => {
                "本地工具可以请求签名。每次都需要你在 30 秒内确认。"
            }
            "SSH key" => "SSH 密钥",
            "SSH keys" => "SSH 密钥",
            "SSH keys that sign without leaving the vault" => "SSH 私钥留在密码库中完成签名",
            "SSH signing history" => "SSH 签名历史",
            "SSH signing request" => "SSH 签名请求",
            "SSN" => "社会保障号",
            "Sample data · no connection to Bitwarden or Vaultwarden" => {
                "示例数据 · 未连接 Bitwarden 或 Vaultwarden"
            }
            "Save PIN" => "保存 PIN",
            "Save appearance" => "保存外观",
            "Save changes" => "保存更改",
            "Save item" => "保存条目",
            "Save recording…" => "保存记录…",
            "Saved accounts stay encrypted on this device." => "已保存的账户以加密形式存储在本机。",
            "Saving recording…" => "正在保存记录…",
            "Saving…" => "正在保存…",
            "Scales text, panels and controls immediately. Save to keep your choice." => {
                "立即缩放文字、面板和控件。保存后下次启动仍然生效。"
            }
            "Search" => "搜索",
            "Search Plicowarden" => "搜索 Plicowarden",
            "Search Sends" => "搜索分享",
            "Search all vaults" => "搜索所有密码库",
            "Search items or commands" => "搜索条目或命令",
            "Search or run a command" => "搜索或运行命令",
            "Search vault or commands" => "搜索密码库或命令",
            "Secure Notes" => "安全笔记",
            "Secure note" => "安全笔记",
            "Secure notes" => "安全笔记",
            "Security" => "安全",
            "Security & organization" => "安全与整理",
            "Security code" => "安全码",
            "Select all visible" => "全选可见条目",
            "Self-hosted" => "自托管",
            "Self-hosted server" => "自托管服务器",
            "Send" => "安全分享",
            "Send deleted." => "分享已删除。",
            "Send email code" => "发送邮件验证码",
            "Send name" => "分享名称",
            "Send password" => "分享密码",
            "Send saved. Copy the link to share it." => "分享已保存，复制链接即可分享。",
            "Send text" => "分享文本",
            "Sending sign-in request…" => "正在发送登录请求…",
            "Sends unavailable" => "分享暂不可用",
            "Server" => "服务器",
            "Server URL" => "服务器网址",
            "Session" => "会话",
            "Set PIN" => "设置 PIN",
            "Set PIN…" => "设置 PIN…",
            "Settings" => "设置",
            "Setup key or otpauth:// URI" => "设置密钥或 otpauth:// 地址",
            "Share encrypted text or a file. You control when the link expires." => {
                "分享加密文本或文件，自行设置链接有效期。"
            }
            "Shortcuts unavailable. Check desktop permissions or conflicting keys." => {
                "快捷键不可用，请检查系统权限或按键冲突。"
            }
            "Show" => "显示",
            "Show all items" => "显示所有条目",
            "Show field value" => "显示字段值",
            "Hide field value" => "隐藏字段值",
            "Show card number" => "显示卡号",
            "Show item ID" => "显示条目 ID",
            "Show item IDs" => "显示条目 ID",
            "Show master password" => "显示主密码",
            "Show password" => "显示密码",
            "Show password history" => "显示密码历史",
            "Show website icons" => "显示网站图标",
            "Showing statistics for the demonstration vault." => "当前显示示例密码库的统计信息。",
            "Sign in" => "登录",
            "Sign in to open your vault." => "登录后打开密码库。",
            "Sign in to share encrypted text and files with a link." => {
                "登录后通过链接分享加密文本和文件。"
            }
            "Sign in to your Plicowarden vault." => "登录你的 Plicowarden 密码库。",
            "Sign with vault SSH keys from OpenSSH and Git." => {
                "在 OpenSSH 和 Git 中使用密码库的 SSH 密钥签名。"
            }
            "Sign-in cancelled." => "已取消登录。",
            "Sign-in request" => "登录请求",
            "Social security number" => "社会保障号",
            "Socket · set SSH_AUTH_SOCK to this path" => "套接字 · 将 SSH_AUTH_SOCK 设为此路径",
            "Sort by name" => "按名称排序",
            "Sort by type" => "按类型排序",
            "Start recording" => "开始记录",
            "State" => "省 / 州",
            "State / province" => "省 / 州",
            "Statistics" => "统计",
            "Status" => "状态",
            "Stop recording" => "停止记录",
            "Strong" => "强",
            "Strong · unique" => "强 · 未重复",
            "Switch account" => "切换账户",
            "Sync" => "同步",
            "Sync now" => "立即同步",
            "Sync progress" => "同步进度",
            "System" => "跟随系统",
            "System language" => "系统语言",
            "Text" => "文本",
            "Text to share" => "要分享的文本",
            "The destination and purpose are not verified. Only allow a request you just initiated. This request expires after 30 seconds." => {
                "目标和用途未经验证。请仅批准刚刚由你发起的请求。请求将在 30 秒后过期。"
            }
            "Theme" => "主题",
            "These cards expire by the end of next month or have already expired." => {
                "这些银行卡已过期或将在下月底前到期。"
            }
            "This cannot be undone." => "此操作无法撤销。",
            "This file will contain your passwords in plain text." => {
                "此文件将以明文保存你的密码。"
            }
            "This item is protected by your master password." => "此条目受主密码保护。",
            "This method is not available in Plicowarden. Choose another verification method or go back." => {
                "Plicowarden 暂不支持此验证方式，请选择其他方式或返回。"
            }
            "Timed out" => "已超时",
            "Title" => "称谓",
            "Toggle sidebar" => "切换侧栏",
            "Touch ID requires signing Plicowarden.app yourself." => {
                "使用 Touch ID 需要自行签名 Plicowarden.app。"
            }
            "Trash" => "回收站",
            "Trash selected" => "将所选条目移至回收站",
            "Try a different keyword or clear the filter." => "试试其他关键词或清除筛选条件。",
            "Try a different keyword or clear the search filter." => {
                "试试其他关键词或清除搜索条件。"
            }
            "Try another result filter." => "试试其他结果筛选条件。",
            "Type" => "类型",
            "UI framework" => "界面框架",
            "Unarchive" => "取消归档",
            "Unarchive selected" => "取消归档所选条目",
            "Unfavorite" => "取消收藏",
            "Unfavorite selected" => "取消收藏所选条目",
            "Unfiled items" => "未分类条目",
            "Unlock" => "解锁",
            "Unlocked" => "已解锁",
            "Unlocking…" => "正在解锁…",
            "Uppercase" => "大写字母",
            "Use 6–32 digits for your PIN." => "PIN 必须为 6–32 位数字。",
            "Use PIN" => "使用 PIN",
            "Use a different password for each account." => "请为每个账户设置不同的密码。",
            "Use at least 8 characters. You will need this password to restore the export." => {
                "请至少使用 8 个字符。恢复此导出文件时需要这个密码。"
            }
            "Use custom title bar" => "使用自定义标题栏",
            "Use master password" => "使用主密码",
            "Use website password rules" => "使用网站密码规则",
            "Username" => "用户名",
            "Utilities" => "工具",
            "VIRTUAL VAULT" => "虚拟密码库",
            "Vault" => "密码库",
            "Vault decryption, local encrypted caching, and SSH private key signing stay isolated inside the background SDK worker. The UI only displays public metadata and explicit approval prompts." => {
                "密码库解密、本地加密缓存和 SSH 私钥签名均在后台 SDK 工作线程中处理。界面仅显示签名请求的公开信息和审批提示。"
            }
            "Vault health" => "密码库健康检查",
            "Vault is up to date." => "密码库已同步。",
            "Vault locked" => "密码库已锁定",
            "Vault locked." => "密码库已锁定。",
            "Vault statistics" => "密码库统计",
            "Verification code" => "验证码",
            "Verification method" => "验证方式",
            "Verification required" => "需要验证",
            "Verify" => "验证",
            "Verify your identity" => "验证身份",
            "Verify your master password to continue." => "先验证主密码再继续。",
            "Verifying…" => "正在验证…",
            "Version" => "版本",
            "Waiting for approval…" => "等待批准…",
            "Weak" => "弱",
            "Weak passwords" => "弱密码",
            "Website" => "网站",
            "Websites (one per line)" => "网站（每行一个）",
            "Welcome back" => "欢迎回来",
            "Word count" => "单词数量",
            "Word separator" => "单词分隔符",
            "Yes" => "是",
            "You can restore it from Trash later." => "稍后可从回收站恢复。",
            "You can restore these items from Trash." => "可以从回收站恢复这些条目。",
            "Your vault is empty" => "密码库为空",
            "Zoom in" => "放大",
            "Zoom out" => "缩小",
            "behind one door." => "一处安全保管。",
            "⌘⇧K  Search · ⌘⇧L  Lock" => "⌘⇧K  搜索 · ⌘⇧L  锁定",
            "Bank accounts" => "银行账户",
            "Bank account" => "银行账户",
            "Passports" => "护照",
            "Passport" => "护照",
            "Driver’s licenses" => "驾驶证",
            "Driver’s license" => "驾驶证",
            "Bank name" => "银行名称",
            "Name on account" => "户名",
            "Account type" => "账户类型",
            "Bank phone" => "银行电话",
            "SWIFT code" => "SWIFT 代码",
            "Account number" => "账号",
            "Routing number" => "银行路由号",
            "Branch number" => "分行代码",
            "National ID number" => "身份证件号码",
            "Surname" => "姓",
            "Given name" => "名",
            "Date of birth" => "出生日期",
            "Sex" => "性别",
            "Place of birth" => "出生地",
            "Nationality" => "国籍",
            "Passport type" => "护照类型",
            "Issuing country" => "签发国家",
            "Issuing authority" => "签发机关",
            "Issue date" => "签发日期",
            "Expiration date" => "到期日期",
            "License class" => "准驾车型",
            "Issuing state" => "签发地区",
            "SSH signing approval" => "SSH 签名审批",
            "Open Plicowarden to review a pending request." => {
                "打开 Plicowarden 查看待审批的请求。"
            }
            "Sign-in approval" => "登录审批",
            "Open Plicowarden to review a pending device request." => {
                "打开 Plicowarden 查看待审批的设备请求。"
            }
            "Bitwarden extension" => "Bitwarden 浏览器扩展",
            "Open Plicowarden to review a browser request." => "打开 Plicowarden 查看浏览器请求。",
            "Connect one browser until the vault locks. Each request requires confirmation here." => {
                "选择一个浏览器，锁库时自动断开。每次请求都需要在这里确认。"
            }
            "In the official extension, enable Unlock with biometrics under Settings → Account security." => {
                "在官方扩展的“设置 → 账号安全”中启用“使用生物识别解锁”。"
            }
            "Disconnect browser" => "断开浏览器",
            "Unlock browser extension?" => "解锁浏览器扩展？",
            "Confirm browser sign-in?" => "确认浏览器身份验证？",
            "Approval shares this account’s vault key with the extension." => {
                "同意后，该账号的密码库密钥将发送给扩展。"
            }
            "This request only verifies your identity." => "此请求仅验证你的身份。",
            "Only approve requests you started. Expires after 45 seconds." => {
                "只批准你自己发起的请求。请求将在 45 秒后失效。"
            }
            "Approve with Touch ID" => "用触控 ID 批准",
            "Approve once" => "仅批准本次",
            _ => source,
        }
    }
}

pub(crate) trait Messages {
    fn chinese(&self) -> bool;
    fn msg<'a>(&self, source: &'a str) -> &'a str;
}
impl Messages for plico_tree::Ui<'_> {
    fn chinese(&self) -> bool {
        self.env::<Language>() == Some(&Language::Chinese)
    }
    fn msg<'a>(&self, source: &'a str) -> &'a str {
        self.env::<Language>()
            .copied()
            .unwrap_or(Language::English)
            .message(source)
    }
}
