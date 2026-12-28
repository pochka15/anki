//! The flags of the one-shot commands. Known flags are taken out wherever they are; the rest are the words.

#[derive(Debug, Default, PartialEq)]
pub struct Opts {
    pub json: bool,
    pub yes: bool,
    pub force: bool,
    pub open: bool,
    pub takeover: bool,
    pub dry_run: bool,
    pub allow_missing: bool,
    /// `-c`: the collection to use instead of the one the TUI has open.
    pub collection: Option<String>,
    pub to: Option<String>,
    pub parent: Option<String>,
    pub q: Option<String>,
    pub a: Option<String>,
    pub q_file: Option<String>,
    pub a_file: Option<String>,
    pub code_file: Option<String>,
    pub field: Option<String>,
    pub words: Vec<String>,
}

pub fn parse(args: &[String]) -> Result<Opts, String> {
    let mut opts = Opts::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match arg.as_str() {
            "--json" => opts.json = true,
            "--yes" => opts.yes = true,
            "--force" => opts.force = true,
            "--open" => opts.open = true,
            "--takeover" => opts.takeover = true,
            "--dry-run" => opts.dry_run = true,
            "--allow-missing" => opts.allow_missing = true,
            "-c" | "--collection" => opts.collection = Some(value(arg)?),
            "--to" => opts.to = Some(value(arg)?),
            "--parent" => opts.parent = Some(value(arg)?),
            "--q" => opts.q = Some(value(arg)?),
            "--a" => opts.a = Some(value(arg)?),
            "--q-file" => opts.q_file = Some(value(arg)?),
            "--a-file" => opts.a_file = Some(value(arg)?),
            "--code-file" => opts.code_file = Some(value(arg)?),
            "--field" => opts.field = Some(value(arg)?),
            _ => opts.words.push(arg.clone()),
        }
    }
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn flags_are_taken_out_wherever_they_are() {
        let opts = parse(&words("a --json b -c Rust c --yes")).unwrap();
        assert_eq!(opts.words, ["a", "b", "c"]);
        assert!(opts.json && opts.yes && !opts.takeover);
        assert_eq!(opts.collection.as_deref(), Some("Rust"));
    }

    #[test]
    fn value_flags_need_a_value() {
        assert_eq!(parse(&words("set --q")).unwrap_err(), "--q needs a value");
        let opts = parse(&words("set --a-file - 3a1f")).unwrap();
        assert_eq!(opts.a_file.as_deref(), Some("-"));
        assert_eq!(opts.words, ["set", "3a1f"]);
    }
}
