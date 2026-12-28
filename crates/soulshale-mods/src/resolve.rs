//! Finding mod jars in `mods/`, following their nested jars, and resolving them the way Fabric
//! Loader does: duplicate ids, client-only mods, built-in mods (`minecraft`, `fabricloader`,
//! `java`), `depends`, `breaks`, `conflicts`, `provides`, cycles and load order.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use soulshale_platform::fs;

use crate::jar::{self, JarKind};
use crate::metadata::{Environment, FabricMetadata, validate_predicates};
use crate::version::{Version, VersionPredicate};

/// The built-in mods every Fabric mod may depend on, with the versions of this server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltinMods {
    /// The Minecraft version (`minecraft`).
    pub minecraft: String,
    /// The Fabric Loader version (`fabricloader`).
    pub fabric_loader: String,
    /// The Java feature release (`java`).
    pub java: String,
}

impl Default for BuiltinMods {
    fn default() -> Self {
        Self {
            minecraft: "1.21.1".into(),
            fabric_loader: "0.20.1".into(),
            java: "21".into(),
        }
    }
}

/// Where a mod came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModSource {
    /// A jar file in `mods/`.
    File(PathBuf),
    /// A jar nested inside another jar: `chain[0]` inside `outer`, `chain[1]` inside that, ...
    Nested {
        /// The top-level jar file in `mods/`.
        outer: PathBuf,
        /// Entry names from the outer jar down to this jar.
        chain: Vec<String>,
    },
}

impl ModSource {
    /// A readable origin, e.g. `mods/foo.jar` or `mods/foo.jar!META-INF/jars/bar.jar`.
    pub fn label(&self) -> String {
        match self {
            Self::File(path) => file_label(path),
            Self::Nested { outer, chain } => {
                let mut label = file_label(outer);
                for entry in chain {
                    label.push('!');
                    label.push_str(entry);
                }
                label
            }
        }
    }
}

fn file_label(path: &Path) -> String {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    format!("mods/{name}")
}

/// A resolved mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedMod {
    /// Its `fabric.mod.json`.
    pub metadata: FabricMetadata,
    /// Where it was found.
    pub source: ModSource,
    /// SHA-256 of the jar (of the nested jar bytes for a nested mod).
    pub sha256: String,
    /// Size of the jar in bytes.
    pub size: u64,
}

/// A mod that is present but not loaded on this side (client-only mods).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedMod {
    /// Mod id.
    pub id: String,
    /// Mod version.
    pub version: String,
    /// Where it was found.
    pub source: String,
    /// Why it is skipped.
    pub reason: String,
}

/// What resolving `mods/` found: mods in load order (dependencies first), skipped mods, warnings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    /// Mods to load, dependencies before dependents.
    pub mods: Vec<ResolvedMod>,
    /// Mods present but not loaded on a dedicated server.
    pub skipped: Vec<SkippedMod>,
    /// Non-fatal remarks (missing recommended mods).
    pub warnings: Vec<String>,
}

/// Options of [`resolve`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolveOptions {
    /// Allowed SHA-256 hashes of the top-level jars in `mods/` (`mods.pins`). Empty allows all.
    pub pins: Vec<String>,
    /// Keep mods whose environment is `client` (tests; a dedicated server skips them).
    pub include_client_only: bool,
    /// Ignore NeoForge jars in `mods/` instead of refusing them (the NeoForge layer plugin
    /// resolves them separately).
    pub skip_neoforge: bool,
}

/// Parses an operator's pin list: comma-separated `hex` or `name=hex` entries, case-insensitive.
pub fn parse_pins(text: &str) -> Vec<String> {
    text.split(',')
        .filter_map(|entry| {
            let value = entry.rsplit('=').next().unwrap_or(entry).trim();
            (!value.is_empty()).then(|| value.to_ascii_lowercase())
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Candidate {
    metadata: FabricMetadata,
    version: Version,
    source: ModSource,
    sha256: String,
    size: u64,
}

/// Resolves the Fabric mods in `mods_dir`. An absent directory has no mods. Every problem is
/// collected and reported together; `Err` lists them in a stable order.
pub fn resolve(
    mods_dir: &Path,
    builtins: &BuiltinMods,
    options: &ResolveOptions,
) -> Result<Resolution, Vec<String>> {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut skipped: Vec<SkippedMod> = Vec::new();

    let inputs = match collect_inputs(mods_dir, options, &mut errors) {
        Ok(inputs) => inputs,
        Err(error) => return Err(vec![error]),
    };
    let active = activate(inputs, builtins, options, &mut errors, &mut skipped);
    let providers = build_providers(&active, builtins, &mut errors);
    let edges = check_relations(&active, builtins, &providers, &mut errors, &mut warnings);

    // Load order: dependencies first, deterministic, with cycles reported.
    let mut state = vec![0u8; active.len()];
    let mut order = Vec::with_capacity(active.len());
    let mut stack = Vec::new();
    for index in 0..active.len() {
        if state[index] == 0 {
            visit(
                index,
                &active,
                &edges,
                &mut state,
                &mut stack,
                &mut order,
                &mut errors,
            );
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mods = order
        .iter()
        .filter_map(|&index| active.get(index))
        .map(|candidate| ResolvedMod {
            metadata: candidate.metadata.clone(),
            source: candidate.source.clone(),
            sha256: candidate.sha256.clone(),
            size: candidate.size,
        })
        .collect();
    Ok(Resolution {
        mods,
        skipped,
        warnings,
    })
}

/// The top-level jars of `mods_dir` and every Fabric mod nested inside them, with descriptors,
/// pins and nested-jar limits checked. Problems are pushed to `errors`.
fn collect_inputs(
    mods_dir: &Path,
    options: &ResolveOptions,
    errors: &mut Vec<String>,
) -> Result<Vec<CandidateInput>, String> {
    let jars = list_jars(mods_dir)?;
    let mut inputs = Vec::new();
    for jar in jars {
        let label = file_label(&jar);
        let read = match jar::read_file(&jar) {
            Ok(read) => read,
            Err(error) => {
                errors.push(format!("{label}: {error}"));
                continue;
            }
        };
        if !options.pins.is_empty() && !options.pins.contains(&read.sha256) {
            errors.push(format!(
                "{label}: SHA-256 {} is not allowed by mods.pins",
                read.sha256
            ));
            continue;
        }
        match read.parsed.kind {
            JarKind::Fabric => {
                let Some(metadata) = read.parsed.metadata else {
                    let reason = read
                        .parsed
                        .metadata_error
                        .unwrap_or_else(|| "invalid fabric.mod.json".into());
                    errors.push(format!("{label}: invalid fabric.mod.json: {reason}"));
                    continue;
                };
                let mut chain = Vec::new();
                collect_candidate(
                    CandidateInput {
                        metadata,
                        source: ModSource::File(jar.clone()),
                        sha256: read.sha256,
                        size: read.size,
                    },
                    &jar,
                    &mut chain,
                    &mut inputs,
                    errors,
                );
            }
            JarKind::NeoForge if options.skip_neoforge => {}
            JarKind::NeoForge => errors.push(describe_other_loader(
                &jar,
                &label,
                "META-INF/neoforge.mods.toml",
                "NeoForge",
                &["neoforge"],
            )),
            JarKind::Forge => errors.push(describe_other_loader(
                &jar,
                &label,
                "META-INF/mods.toml",
                "Forge",
                &["forge"],
            )),
            JarKind::Bukkit => errors.push(format!(
                "{label}: this is a Bukkit/Paper plugin (plugin.yml or paper-plugin.yml); put it into plugins/ instead of mods/ (the Open Bukkit Layer loads it)"
            )),
            JarKind::Unknown => {
                errors.push(format!("{label}: no fabric.mod.json; not a Fabric mod"));
            }
        }
    }
    Ok(inputs)
}

/// The refusal message of a NeoForge or Forge jar. When its descriptor can be read (see
/// `crate::neoforge`), the message names the mods and the loader/Minecraft ranges they declare.
fn describe_other_loader(
    jar: &Path,
    label: &str,
    descriptor: &str,
    product: &str,
    loader_ids: &[&str],
) -> String {
    const DESCRIPTOR_LIMIT: u64 = 1 << 20;
    let generic = format!(
        "{label}: {product} mods are not supported yet (found {descriptor}); see docs/MOD_COMPATIBILITY.md"
    );
    let Ok(text) = jar::read_text_entry(jar, descriptor, DESCRIPTOR_LIMIT) else {
        return generic;
    };
    let Ok(meta) = crate::neoforge::parse(&text) else {
        return generic;
    };
    let ranges = meta.required_ranges(loader_ids);
    let needs = if ranges.is_empty() {
        String::new()
    } else {
        format!(
            " (requires {})",
            ranges
                .iter()
                .map(|(owner, dep, range)| format!("{owner} -> {dep} {range}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "{label}: {product} mod {} is not supported yet (found {descriptor}){needs}; see docs/MOD_COMPATIBILITY.md",
        meta.describe_mods()
    )
}

/// Validates versions and predicates, skips client-only mods, refuses reserved built-in ids and
/// duplicate ids, and turns the inputs into active candidates.
fn activate(
    inputs: Vec<CandidateInput>,
    builtins: &BuiltinMods,
    options: &ResolveOptions,
    errors: &mut Vec<String>,
    skipped: &mut Vec<SkippedMod>,
) -> Vec<Candidate> {
    let mut active: Vec<Candidate> = Vec::new();
    let mut by_id: BTreeMap<String, usize> = BTreeMap::new();
    for input in inputs {
        let label = input.source.label();
        if builtin_version(&input.metadata.id, builtins).is_some() {
            errors.push(format!(
                "{label}: mod id `{}` is reserved for the built-in mod",
                input.metadata.id
            ));
            continue;
        }
        let version = match Version::parse(&input.metadata.version) {
            Ok(version) => version,
            Err(error) => {
                errors.push(format!(
                    "{label}: `version` is not a valid version: {error}"
                ));
                continue;
            }
        };
        if let Err(error) = validate_predicates(&input.metadata) {
            errors.push(format!("{label}: {error}"));
            continue;
        }
        let id = input.metadata.id.to_ascii_lowercase();
        if input.metadata.environment == Environment::Client && !options.include_client_only {
            skipped.push(SkippedMod {
                id: input.metadata.id,
                version: input.metadata.version,
                source: label,
                reason: "client-only mod (environment \"client\")".into(),
            });
            continue;
        }
        if let Some(&existing) = by_id.get(&id) {
            errors.push(format!(
                "duplicate mod id `{}`: {} and {label}",
                input.metadata.id,
                active[existing].source.label()
            ));
            continue;
        }
        by_id.insert(id, active.len());
        active.push(Candidate {
            metadata: input.metadata,
            version,
            source: input.source,
            sha256: input.sha256,
            size: input.size,
        });
    }
    active
}

/// What other mods can depend on: active mod ids and the ids they `provides`.
fn build_providers(
    active: &[Candidate],
    builtins: &BuiltinMods,
    errors: &mut Vec<String>,
) -> BTreeMap<String, usize> {
    let mut providers: BTreeMap<String, usize> = BTreeMap::new();
    for (index, candidate) in active.iter().enumerate() {
        providers
            .entry(candidate.metadata.id.to_ascii_lowercase())
            .or_insert(index);
    }
    for (index, candidate) in active.iter().enumerate() {
        for provided in &candidate.metadata.provides {
            let key = provided.to_ascii_lowercase();
            if builtin_version(&key, builtins).is_some() {
                errors.push(format!(
                    "{}: `provides` names the built-in mod `{provided}`",
                    candidate.source.label()
                ));
                continue;
            }
            if let Some(&owner) = providers.get(&key) {
                if owner != index {
                    errors.push(format!(
                        "duplicate provided mod id `{provided}`: {} and {}",
                        active[owner].source.label(),
                        candidate.source.label()
                    ));
                }
                continue;
            }
            providers.insert(key, index);
        }
    }
    providers
}

/// Checks `depends`, `breaks`, `conflicts` and `recommends` of every active mod and returns the
/// dependency edges between active mods (indices).
fn check_relations(
    active: &[Candidate],
    builtins: &BuiltinMods,
    providers: &BTreeMap<String, usize>,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> Vec<BTreeSet<usize>> {
    let mut edges: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); active.len()];
    for (index, candidate) in active.iter().enumerate() {
        let own = &candidate.metadata;
        let label = candidate.source.label();
        for (dep, raw_predicates) in &own.depends {
            match lookup(dep, builtins, providers, active) {
                Some((version, provider)) => {
                    check_dependency(own, &version, dep, raw_predicates, &label, errors);
                    if let Some(provider) = provider
                        && provider != index
                    {
                        edges[index].insert(provider);
                    }
                }
                None => errors.push(format!(
                    "mod `{}` requires `{dep}` `{}`, which is missing ({label})",
                    own.id,
                    raw_predicates.join(" ")
                )),
            }
        }
        check_incompatibilities(
            own,
            "breaks",
            &own.breaks,
            builtins,
            providers,
            active,
            &label,
            errors,
        );
        check_incompatibilities(
            own,
            "conflicts",
            &own.conflicts,
            builtins,
            providers,
            active,
            &label,
            errors,
        );
        for (dep, raw_predicates) in &own.recommends {
            if lookup(dep, builtins, providers, active).is_none() {
                warnings.push(format!(
                    "mod `{}` recommends `{dep}` `{}`, which is missing",
                    own.id,
                    raw_predicates.join(" ")
                ));
            }
        }
    }
    edges
}

fn check_dependency(
    own: &FabricMetadata,
    version: &Version,
    dep: &str,
    raw_predicates: &[String],
    label: &str,
    errors: &mut Vec<String>,
) {
    for raw in raw_predicates {
        match VersionPredicate::parse(raw) {
            Ok(predicate) if predicate.matches(version) => {}
            Ok(predicate) => errors.push(format!(
                "mod `{}` requires `{dep}` `{predicate}`, but {version} is present ({label})",
                own.id
            )),
            Err(error) => errors.push(format!("{label}: {error}")),
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "one helper for both `breaks` and `conflicts` keeps their message formats together"
)]
fn check_incompatibilities(
    own: &FabricMetadata,
    kind: &str,
    map: &BTreeMap<String, Vec<String>>,
    builtins: &BuiltinMods,
    providers: &BTreeMap<String, usize>,
    active: &[Candidate],
    label: &str,
    errors: &mut Vec<String>,
) {
    for (other, raw_predicates) in map {
        let Some((version, _)) = lookup(other, builtins, providers, active) else {
            continue;
        };
        for raw in raw_predicates {
            match VersionPredicate::parse(raw) {
                Ok(predicate) if predicate.matches(&version) => errors.push(format!(
                    "mod `{}` {kind} `{other}` `{predicate}`, and {version} is present ({label})",
                    own.id
                )),
                Ok(_) => {}
                Err(error) => errors.push(format!("{label}: {error}")),
            }
        }
    }
}

fn builtin_version(id: &str, builtins: &BuiltinMods) -> Option<String> {
    match id.to_ascii_lowercase().as_str() {
        "minecraft" => Some(builtins.minecraft.clone()),
        "fabricloader" => Some(builtins.fabric_loader.clone()),
        "java" => Some(builtins.java.clone()),
        _ => None,
    }
}

/// The version of `id` and the active mod that provides it, if any.
fn lookup(
    id: &str,
    builtins: &BuiltinMods,
    providers: &BTreeMap<String, usize>,
    active: &[Candidate],
) -> Option<(Version, Option<usize>)> {
    if let Some(raw) = builtin_version(id, builtins) {
        return Version::parse(&raw).ok().map(|version| (version, None));
    }
    let index = *providers.get(&id.to_ascii_lowercase())?;
    active
        .get(index)
        .map(|candidate| (candidate.version.clone(), Some(index)))
}

#[allow(
    clippy::too_many_arguments,
    reason = "the graph walk keeps its state explicit"
)]
fn visit(
    index: usize,
    active: &[Candidate],
    edges: &[BTreeSet<usize>],
    state: &mut [u8],
    stack: &mut Vec<usize>,
    order: &mut Vec<usize>,
    errors: &mut Vec<String>,
) {
    match state.get(index).copied().unwrap_or(0) {
        2 => return,
        1 => {
            let start = stack.iter().position(|&i| i == index).unwrap_or(0);
            let mut names: Vec<&str> = stack
                .get(start..)
                .unwrap_or(&[])
                .iter()
                .filter_map(|&i| active.get(i).map(|c| c.metadata.id.as_str()))
                .collect();
            if let Some(current) = active.get(index) {
                names.push(current.metadata.id.as_str());
            }
            errors.push(format!("circular dependency: {}", names.join(" -> ")));
            return;
        }
        _ => {}
    }
    state[index] = 1;
    stack.push(index);
    for &next in edges.get(index).into_iter().flatten() {
        visit(next, active, edges, state, stack, order, errors);
    }
    stack.pop();
    state[index] = 2;
    order.push(index);
}

/// What `collect_candidate` needs to know about a jar before it is validated.
struct CandidateInput {
    metadata: FabricMetadata,
    source: ModSource,
    sha256: String,
    size: u64,
}

/// Adds a Fabric mod and every Fabric mod nested inside its jar (recursively) to `inputs`.
fn collect_candidate(
    input: CandidateInput,
    outer: &Path,
    chain: &mut Vec<String>,
    inputs: &mut Vec<CandidateInput>,
    errors: &mut Vec<String>,
) {
    let label = input.source.label();
    let nested_files = input.metadata.jars.clone();
    inputs.push(input);
    for file in nested_files {
        chain.push(file);
        let nested_label = format!("{label}!{}", chain.join("!"));
        if chain.len() > jar::MAX_NESTING_DEPTH {
            errors.push(format!(
                "{nested_label}: nested jars deeper than {} levels are not supported",
                jar::MAX_NESTING_DEPTH
            ));
            chain.pop();
            continue;
        }
        match jar::read_nested(outer, chain) {
            Ok(nested) if nested.parsed.kind != JarKind::Fabric => errors.push(format!(
                "{nested_label}: nested jar is not a Fabric mod ({})",
                nested.parsed.kind.describe()
            )),
            Ok(nested) => {
                if let Some(metadata) = nested.parsed.metadata {
                    collect_candidate(
                        CandidateInput {
                            metadata,
                            source: ModSource::Nested {
                                outer: outer.to_path_buf(),
                                chain: chain.clone(),
                            },
                            sha256: nested.sha256,
                            size: nested.size,
                        },
                        outer,
                        chain,
                        inputs,
                        errors,
                    );
                } else {
                    let reason = nested
                        .parsed
                        .metadata_error
                        .unwrap_or_else(|| "invalid fabric.mod.json".into());
                    errors.push(format!("{nested_label}: invalid fabric.mod.json: {reason}"));
                }
            }
            Err(error) => errors.push(format!("{nested_label}: {error}")),
        }
        chain.pop();
    }
}

/// The top-level `*.jar` files of `mods_dir`, sorted by name.
fn list_jars(mods_dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !mods_dir.exists() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(mods_dir).map_err(|e| format!("{}: {e}", mods_dir.display()))?;
    let mut jars = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", mods_dir.display()))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let is_jar = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"));
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        if is_jar && is_file {
            jars.push(path);
        }
    }
    jars.sort();
    Ok(jars)
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} mod(s)", self.mods.len())?;
        if !self.skipped.is_empty() {
            let _ = write!(f, ", {} skipped", self.skipped.len());
        }
        for warning in &self.warnings {
            let _ = write!(f, "\nwarning: {warning}");
        }
        Ok(())
    }
}
