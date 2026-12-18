//! The `[csharp]` table of a project file: how an export compiles the game's C#.

use super::{find, Item, ProjectError, Reader};

/// What the `[csharp]` table says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Csharp {
    /// Which compiler an export takes the game's C# to: `fusion = "dotnet"` (`Some(false)`),
    /// .NET on every route; `"native"` (`Some(true)`), which also makes a mixed game's marked
    /// scripts Fusion's on a desktop; nothing said (`None`), the export's default, .NET's
    /// until Fusion's speed is measured (docs/fusion-native.md).
    pub(crate) fusion: Option<bool>,
    /// How a web export makes the C# .NET runs in the page: `web = "ahead"` or `"simd"`
    /// compiled ahead of time (`Some(true)`), `"interpreted"` (`Some(false)`), and nothing
    /// said (`None`): ahead of time when .NET's tools for it are on the machine.
    pub(crate) web: Option<bool>,
    /// `web = "simd"`: ahead of time, the runtime keeping its code for WebAssembly's SIMD.
    pub(crate) simd: bool,
}

impl Reader<'_> {
    /// Reads the `[csharp]` table: whether `fusion` is "dotnet" (an export takes the game's
    /// C# to .NET, also when Fusion compiles it whole) or "native" (Fusion's as well for a
    /// mixed game's marked scripts on a desktop), and how `web` says a web export makes the
    /// C# that .NET runs in the page.
    pub(super) fn csharp(&self, item: Item<'_, '_>) -> Result<Csharp, ProjectError> {
        let csharp = self.table("csharp", item)?;
        self.only(csharp, "csharp.", &super::keys::names(super::keys::CSHARP))?;
        let mut read = Csharp::default();
        let wrong = |key: &str, item: Item<'_, '_>, problem: String| ProjectError::BadValue {
            path: format!("csharp.{key}"),
            problem,
            line: self.line(item.span().start),
        };
        if let Some(item) = find(csharp, "fusion") {
            read.fusion = match self.string("csharp.fusion", item)?.as_str() {
                "dotnet" => Some(false),
                "native" => Some(true),
                other => return Err(wrong("fusion", item, format!(
                    "is \"{other}\", but must be \"dotnet\" (.NET compiles the game's C# for every export, also when Fusion compiles it whole) or \"native\" (Fusion compiles what it can: the whole game, or on a desktop a mixed game's marked scripts)."
                ))),
            };
        }
        if let Some(item) = find(csharp, "web") {
            (read.web, read.simd) = match self.string("csharp.web", item)?.as_str() {
                "ahead" => (Some(true), false),
                "simd" => (Some(true), true),
                "interpreted" => (Some(false), false),
                other => return Err(wrong("web", item, format!(
                    "is \"{other}\", but must be \"ahead\" (the game's C# compiled ahead of time for a web page, which is also what an export does with nothing said when .NET's tools for it are on the machine), \"simd\" (the same, the runtime keeping its code for WebAssembly's SIMD: a larger download) or \"interpreted\"."
                ))),
            };
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;

    #[test]
    fn which_compiler_is_said_by_name_and_nothing_said_is_left_to_what_fusion_compiles() {
        let native = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap().csharp.fusion)
        };
        assert_eq!(native(""), Ok(None));
        assert_eq!(native("[csharp]\n"), Ok(None));
        assert_eq!(native("[csharp]\nfusion = \"dotnet\"\n"), Ok(Some(false)));
        assert_eq!(native("[csharp]\nfusion = \"native\"\n"), Ok(Some(true)));
        let wrong = native("[csharp]\nfusion = \"wasm\"\n").unwrap_err();
        assert_eq!(wrong.line(), Some(3), "{wrong}");
        assert!(wrong.to_string().contains("csharp.fusion"), "{wrong}");
        assert!(native("[csharp]\naot = true\n").is_err(), "an unknown key is refused by name");
    }

    #[test]
    fn how_a_web_export_makes_the_csharp_is_said_by_name_and_nothing_said_is_left_to_the_export() {
        let web = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| {
                let csharp = project.unwrap().csharp;
                (csharp.web, csharp.simd)
            })
        };
        assert_eq!(web(""), Ok((None, false)));
        assert_eq!(web("[csharp]\nfusion = \"native\"\n"), Ok((None, false)));
        assert_eq!(web("[csharp]\nweb = \"ahead\"\n"), Ok((Some(true), false)));
        assert_eq!(web("[csharp]\nweb = \"simd\"\n"), Ok((Some(true), true)));
        assert_eq!(web("[csharp]\nweb = \"interpreted\"\n"), Ok((Some(false), false)));
        let wrong = web("[csharp]\nweb = \"jit\"\n").unwrap_err();
        assert_eq!(wrong.line(), Some(3), "{wrong}");
        assert!(wrong.to_string().contains("csharp.web"), "{wrong}");
    }
}
