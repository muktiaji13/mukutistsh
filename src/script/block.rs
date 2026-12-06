use std::fmt;

/// Supported scripting, query, shell, and compiled languages in `.mkti` blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Language {
    Python,
    Node,
    TypeScript,
    Rust,
    C,
    Cpp,
    Go,
    Nim,
    Shell,
    PowerShell,
    Sql,
    Lua,
    Php,
}

impl Language {
    pub const ALL: [Language; 13] = [
        Language::Python,
        Language::Node,
        Language::TypeScript,
        Language::Rust,
        Language::C,
        Language::Cpp,
        Language::Go,
        Language::Nim,
        Language::Shell,
        Language::PowerShell,
        Language::Sql,
        Language::Lua,
        Language::Php,
    ];

    /// Resolve canonical language names and common aliases (case-insensitive).
    pub fn from_alias(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "python" | "py" => Some(Self::Python),
            "node" | "nodejs" | "js" | "javascript" => Some(Self::Node),
            "ts" | "typescript" => Some(Self::TypeScript),
            "rust" | "rs" => Some(Self::Rust),
            "c" => Some(Self::C),
            "cpp" | "c++" | "cxx" => Some(Self::Cpp),
            "go" | "golang" => Some(Self::Go),
            "nim" => Some(Self::Nim),
            "sh" | "bash" | "shell" => Some(Self::Shell),
            "pwsh" | "powershell" | "ps1" => Some(Self::PowerShell),
            "sql" | "sqlite" | "sqlite3" => Some(Self::Sql),
            "lua" | "luajit" => Some(Self::Lua),
            "php" => Some(Self::Php),
            _ => None,
        }
    }

    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Node => "node",
            Self::TypeScript => "ts",
            Self::Rust => "rust",
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::Go => "go",
            Self::Nim => "nim",
            Self::Shell => "sh",
            Self::PowerShell => "pwsh",
            Self::Sql => "sql",
            Self::Lua => "lua",
            Self::Php => "php",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::Node => "Node",
            Self::TypeScript => "TypeScript",
            Self::Rust => "Rust",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Go => "Go",
            Self::Nim => "Nim",
            Self::Shell => "Shell",
            Self::PowerShell => "PowerShell",
            Self::Sql => "SQLite",
            Self::Lua => "Lua",
            Self::Php => "PHP",
        }
    }

    pub fn is_compiled(self) -> bool {
        matches!(
            self,
            Self::Rust | Self::C | Self::Cpp | Self::Go | Self::Nim
        )
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_name())
    }
}

/// A parsed language block extracted from a `.mkti` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptBlock {
    pub index: usize,
    pub language: Language,
    pub code: String,
    pub start_line: usize,
    pub end_line: usize,
}
