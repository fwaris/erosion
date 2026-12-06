use clap::{Parser, Subcommand};
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
    str::FromStr,
};

const RESERVED: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(
    bin_name = "cargo erosion",
    version,
    about = "Create standalone Erosion apps"
)]
struct Cli {
    #[command(subcommand)]
    command: AppCommand,
}

#[derive(Subcommand)]
enum AppCommand {
    /// Create an Android and iOS app in a new or empty directory.
    New {
        /// Destination directory. Its final component supplies the Rust package name.
        directory: PathBuf,
        /// Android application ID and iOS bundle identifier (for example, com.example.myapp).
        #[arg(long)]
        id: AppId,
        /// Display name. Defaults to a name derived from the directory.
        #[arg(long)]
        name: Option<String>,
    },
}

#[derive(Clone, Debug)]
struct AppId(String);

impl FromStr for AppId {
    type Err = &'static str;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        if value.contains('.')
            && value.split('.').all(|part| {
                part.starts_with(|c: char| c.is_ascii_alphabetic())
                    && part.bytes().all(|b| b.is_ascii_alphanumeric())
                    && !RESERVED.contains(&part)
            })
        {
            Ok(Self(value.to_owned()))
        } else {
            Err("Use a reverse-domain identifier with letter-led alphanumeric components, such as com.example.myapp.")
        }
    }
}

struct App {
    directory: PathBuf,
    package: String,
    id: AppId,
    name: String,
}

impl App {
    fn new(directory: PathBuf, id: AppId, name: Option<String>) -> Result<Self> {
        let package = directory
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or("Missing directory name")?
            .to_owned();
        if !package.starts_with(|c: char| c.is_ascii_lowercase())
            || !package
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
        {
            return Err(
                "Use a lowercase Cargo package name for the directory, beginning with a letter."
                    .into(),
            );
        }
        let name = name.unwrap_or_else(|| {
            package
                .split(['-', '_'])
                .filter(|s| !s.is_empty())
                .map(|s| s[..1].to_ascii_uppercase() + &s[1..])
                .collect::<Vec<_>>()
                .join(" ")
        });
        if name.trim().is_empty() || name.chars().any(char::is_control) {
            return Err("Supply a nonempty, single-line app name.".into());
        }
        Ok(Self {
            directory,
            package,
            id,
            name,
        })
    }

    fn render(&self, root: &Path) -> Result<()> {
        macro_rules! templates {
            ($($file:literal),+ $(,)?) => {
                [$(($file, include_str!(concat!("../template/", $file)))),+]
            };
        }
        for (file, source) in templates![
            "Cargo.toml.in",
            "AGENTS.md",
            "src/lib.rs",
            "android/settings.gradle",
            "android/app/build.gradle",
            "android/app/src/main/AndroidManifest.xml",
            "ios/project.yml",
            "ios/Assets.xcassets/Contents.json",
            "ios/Assets.xcassets/AppIcon.appiconset/Contents.json",
            "scripts/run-android.ps1",
            "scripts/run-ios.sh",
            "scripts/run-android.sh",
            "examples/erosion-root.rs",
            "README.md"
        ] {
            let path = root.join(file.trim_end_matches(".in"));
            fs::create_dir_all(path.parent().unwrap())?;
            let content = source
                .replace("@REV@", env!("EROSION_REV"))
                .replace("@URL@", env!("CARGO_PKG_REPOSITORY"))
                .replace("@ID@", &self.id.0)
                .replace("@PACKAGE@", &self.package);
            // Display names are data. Insert them only after substituting all identity tokens.
            let content = if file == "ios/project.yml" {
                content.replace(
                    "@YAML_NAME@",
                    &format!("'{}'", self.name.replace('\'', "''")),
                )
            } else {
                content.replace("@NAME@", &self.name)
            };
            fs::write(path, content)?;
        }
        fs::write(
            root.join("ios/Assets.xcassets/AppIcon.appiconset/AppIcon.png"),
            include_bytes!("../template/ios/Assets.xcassets/AppIcon.appiconset/AppIcon.png"),
        )?;
        let strings = root.join("android/app/src/main/res/values");
        fs::create_dir_all(&strings)?;
        let label = self
            .name
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        fs::write(strings.join("strings.xml"),format!("<resources><string name=\"app_name\" formatted=\"false\">\"{label}\"</string></resources>\n"))?;
        fs::write(root.join("app-name.txt"), &self.name)?;
        fs::write(
            root.join("rust-toolchain.toml"),
            include_str!("../../rust-toolchain.toml"),
        )?;
        fs::write(root.join(".gitignore"),"/target/\nbuild/\n.gradle/\n/android/local.properties\n/ios/generated/\n/ios/*.xcodeproj/\n.DS_Store\n")?;
        fs::write(root.join(".gitattributes"), "*.sh text eol=lf\n")?;
        Ok(())
    }
}

fn check_empty(dir: &Path) -> Result<()> {
    for item in fs::read_dir(dir)? {
        if item?.file_name() != ".git" {
            return Err(format!("{} already contains files", dir.display()).into());
        }
    }
    Ok(())
}

fn run(tool: &str, args: &[&str], dir: &Path) -> Result<()> {
    if !Command::new(tool)
        .args(args)
        .current_dir(dir)
        .status()?
        .success()
    {
        return Err(format!("{tool} {} failed", args.join(" ")).into());
    }
    Ok(())
}

fn generate(app: App) -> Result<()> {
    let dest = env::current_dir()?.join(&app.directory);
    if dest.exists() {
        check_empty(&dest)?;
    }
    let parent = dest.parent().ok_or("Missing parent directory")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".erosion-new-")
        .tempdir_in(parent)?;
    app.render(stage.path())?;
    run("cargo", &["generate-lockfile"], stage.path())?;
    // Finish dependency resolution before touching an existing empty repository.
    if !dest.join(".git").exists() {
        run("git", &["init", "-q"], stage.path())?;
    }
    if !dest.exists() {
        fs::rename(stage.path(), &dest)?;
    } else {
        check_empty(&dest)?;
        let mut moved = Vec::new();
        let entries = fs::read_dir(stage.path())?.collect::<std::io::Result<Vec<_>>>()?;
        for entry in entries {
            let name = entry.file_name();
            let from = stage.path().join(&name);
            let to = dest.join(&name);
            if let Err(error) = fs::rename(&from, &to) {
                for (to, from) in moved.into_iter().rev() {
                    fs::rename(to, from)?;
                }
                return Err(error.into());
            }
            moved.push((to, from));
        }
    }
    println!("Created {} in {}", app.name, dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<App> {
        let cli =
            Cli::try_parse_from(std::iter::once("cargo-erosion").chain(args.iter().copied()))?;
        let AppCommand::New {
            directory,
            id,
            name,
        } = cli.command;
        App::new(directory, id, name)
    }

    #[test]
    fn validates_identity_and_derives_display_name() {
        let app = parse(&["new", "my-app", "--id", "org.example.counter"]).unwrap();
        assert_eq!(app.name, "My App");
        for id in ["counter", "org..counter", "org.1counter", "org.class"] {
            assert!(parse(&["new", "my-app", "--id", id]).is_err());
        }
        assert!(parse(&["new", "bad name", "--id", "org.example.counter"]).is_err());
    }

    #[test]
    fn renders_the_custom_name_and_shared_platform_id() {
        let app = parse(&[
            "new",
            "counter",
            "--name",
            "Field Counter",
            "--id",
            "org.example.counter",
        ])
        .unwrap();
        let root = tempfile::tempdir().unwrap();
        app.render(root.path()).unwrap();
        assert_eq!(
            fs::read_to_string(root.path().join("app-name.txt")).unwrap(),
            "Field Counter"
        );
        // Both native hosts must request the name registered by the Rust entry point.
        for file in ["src/lib.rs", "android/app/src/main/AndroidManifest.xml", "ios/project.yml"] {
            assert!(fs::read_to_string(root.path().join(file)).unwrap().contains("\"app-counter\""), "{file}");
        }
        for file in ["android/app/build.gradle", "ios/project.yml"] {
            assert!(
                fs::read_to_string(root.path().join(file))
                    .unwrap()
                    .contains("org.example.counter"),
                "{file}"
            );
        }
    }

    #[test]
    fn preserves_an_occupied_directory() {
        let directory = tempfile::tempdir().unwrap();
        let keep = directory.path().join("README.md");
        fs::write(&keep, "existing").unwrap();
        let mut app = parse(&["new", "my-app", "--id", "org.example.counter"]).unwrap();
        app.directory = directory.path().to_owned();
        assert!(generate(app).is_err());
        assert_eq!(fs::read_to_string(keep).unwrap(), "existing");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}

fn main() {
    // Cargo passes the subcommand name as the first argument to external commands.
    let mut args = env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "erosion") {
        args.next();
    }
    let cli = Cli::parse_from(std::iter::once("cargo-erosion".into()).chain(args));
    let AppCommand::New {
        directory,
        id,
        name,
    } = cli.command;
    if let Err(error) = App::new(directory, id, name).and_then(generate) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
