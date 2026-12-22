//! Module keys for a test file's imports and mock specifiers, resolved alike.

use super::subject_calls::SubjectCall;
use crate::profiles::{registry, ImportResolver, ModuleProfile};
use crate::spine::ir::{ImportContext, ImportPhase};
use crate::spine::parser::ParsedFile;
use std::path::{Path, PathBuf};

/// One imported name the test calls, and the module member the call reaches.
pub(super) struct ReachedMember {
    pub binding: String,
    pub module: String,
    pub member: Option<String>,
    pub line: usize,
}

pub(super) struct ModuleKeys<'a> {
    path: &'a Path,
    profile: &'static dyn ModuleProfile,
    resolver: Box<dyn ImportResolver>,
    root: PathBuf,
    package: String,
}

impl<'a> ModuleKeys<'a> {
    pub fn for_file(file: &'a ParsedFile) -> Self {
        let profile = registry::module_profile(file.language);
        let root = profile.root_for(&file.path);
        let name = profile.module_name(&file.path, &root);
        Self {
            path: &file.path,
            profile,
            resolver: profile.import_resolver(),
            package: profile.containing_package(&name, profile.is_package_index(&file.path)),
            root,
        }
    }

    pub fn import(&mut self, import: &ImportContext) -> String {
        self.resolver
            .resolve_target(import, &self.package, self.path, &self.root)
    }

    pub fn specifier(&mut self, specifier: &str) -> String {
        self.import(&ImportContext {
            source_module: String::new(),
            target_module: specifier.to_string(),
            imported_symbols: Vec::new(),
            bindings: Vec::new(),
            binding_phases: Vec::new(),
            line: 0,
            column: 0,
            phase: ImportPhase::Runtime,
            is_inline: false,
            is_module_decl: false,
            is_reexport: false,
            enclosing_scope: None,
        })
    }

    /// Members reached by `call` paths (`name`, `name.member`) through `import`.
    pub fn reached(
        &mut self,
        import: &ImportContext,
        calls: &[SubjectCall<'_>],
    ) -> Vec<ReachedMember> {
        let hits: Vec<(usize, &SubjectCall<'_>)> = calls
            .iter()
            .filter_map(|call| {
                let root = call.target.split('.').next()?;
                let index = import.bindings.iter().position(|binding| binding == root)?;
                Some((index, call))
            })
            .collect();
        if hits.is_empty() {
            return Vec::new();
        }
        let module = self.import(import);
        hits.into_iter()
            .flat_map(|(index, call)| self.members(import, index, &module, call))
            .collect()
    }

    fn members(
        &self,
        import: &ImportContext,
        index: usize,
        module: &str,
        call: &SubjectCall<'_>,
    ) -> Vec<ReachedMember> {
        let binding = &import.bindings[index];
        let member = call.target.split('.').nth(1);
        let symbol = import
            .imported_symbols
            .get(index)
            .filter(|symbol| symbol.as_str() != "*");
        let submodule = symbol
            .and_then(|symbol| self.profile.submodule_candidate(module, symbol))
            .zip(member)
            .map(|(submodule, member)| ReachedMember {
                binding: binding.clone(),
                module: submodule,
                member: Some(member.to_string()),
                line: call.line,
            });
        let direct = ReachedMember {
            binding: binding.clone(),
            module: module.to_string(),
            member: symbol.cloned().or(member.map(str::to_string)),
            line: call.line,
        };
        submodule.into_iter().chain([direct]).collect()
    }
}
