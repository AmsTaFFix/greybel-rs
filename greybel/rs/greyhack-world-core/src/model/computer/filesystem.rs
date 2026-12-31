use greyhack_behaviour::path::ROOT;
use greyhack_behaviour::{
    FileData, MAX_SYMLINKS, METADATA_SIZE, Permission, PermissionSet, Principal, path,
};

use crate::model::{ComputerId, Library};
use crate::{FileFailure, User};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    Folder,
    File(FileData),
}

/// Children are ordered folders first, then files, each in insertion order.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: NodeId,
    pub computer: ComputerId,
    pub parent: Option<NodeId>,
    /// `/` identifies the root folder.
    pub path: String,
    pub owner: String,
    pub group: String,
    pub permissions: PermissionSet,
    /// Empty for non-symlinks.
    pub symlink: String,
    pub is_protected: bool,
    /// Last content change (`Fichero.timestampTicks`).
    pub timestamp: u64,
    pub kind: NodeKind,
}

impl Node {
    #[must_use]
    pub fn is_immutable_in_root(&self) -> bool {
        self.is_protected && self.path != ROOT && path::parent(&self.path) == ROOT
    }

    #[must_use]
    pub fn name(&self) -> &str {
        if self.path == ROOT {
            ROOT
        } else {
            path::file_name(&self.path)
        }
    }

    #[must_use]
    pub fn is_folder(&self) -> bool {
        self.permissions.is_folder()
    }

    #[must_use]
    pub fn is_symlink(&self) -> bool {
        !self.symlink.is_empty()
    }

    #[must_use]
    pub fn data(&self) -> Option<&FileData> {
        match &self.kind {
            NodeKind::File(data) => Some(data),
            NodeKind::Folder => None,
        }
    }

    pub fn data_mut(&mut self) -> Option<&mut FileData> {
        match &mut self.kind {
            NodeKind::File(data) => Some(data),
            NodeKind::Folder => None,
        }
    }

    #[must_use]
    pub fn can_read(&self, user: Option<&User>) -> bool {
        self.permissions.allows(
            Permission::Read,
            &self.owner,
            &self.group,
            user.map(|user| Principal::new(&user.name, &user.groups)),
        )
    }

    #[must_use]
    pub fn can_write(&self, user: Option<&User>) -> bool {
        !self.is_protected
            && self.permissions.allows(
                Permission::Write,
                &self.owner,
                &self.group,
                user.map(|user| Principal::new(&user.name, &user.groups)),
            )
    }

    #[must_use]
    pub fn can_execute(&self, user: Option<&User>) -> bool {
        self.permissions.allows(
            Permission::Execute,
            &self.owner,
            &self.group,
            user.map(|user| Principal::new(&user.name, &user.groups)),
        )
    }

    pub fn try_set_permissions(
        &mut self,
        permissions: PermissionSet,
        user: Option<&User>,
    ) -> Result<(), FileFailure> {
        let Some(user) = user else {
            return Err(FileFailure::NoPermission);
        };

        if !user.is_root() && user.name != self.owner {
            return Err(FileFailure::NoPermission);
        }

        if self.is_protected {
            return Err(FileFailure::SystemFile);
        }

        self.permissions = permissions;

        Ok(())
    }

    /// Folder size excludes its contents (`GetSizeBytes`).
    #[must_use]
    pub fn own_size(&self, metadata: bool) -> u64 {
        if self.is_symlink() {
            return self.symlink.len() as u64;
        }

        match &self.kind {
            NodeKind::Folder if metadata => METADATA_SIZE,
            NodeKind::Folder => 0,
            NodeKind::File(data) if data.is_binary() || !metadata => data.size,
            NodeKind::File(data) => data.size + METADATA_SIZE,
        }
    }
}

/// Grey Hack `Fichero.FiltrarContenidoCopiable`.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyReport {
    /// The copy, or the merged existing folder.
    pub node: Node,
    pub partial: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CopyPlan {
    pub new_entries: usize,
    pub file_size: u64,
    pub partial: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FolderDraft {
    pub folders: Vec<NodeId>,
    pub files: Vec<NodeId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DraftKind {
    Folder(FolderDraft),
    File(FileData),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeDraft<L = Library> {
    pub name: String,
    pub parent: Option<NodeId>,
    pub owner: String,
    pub group: String,
    pub permissions: PermissionSet,
    /// Empty for non-symlinks.
    pub symlink: String,
    pub is_protected: bool,
    /// Zero requests an inherited initial age from `add`.
    pub timestamp: u64,
    pub kind: DraftKind,
    pub library: Option<Box<L>>,
}

impl<L> NodeDraft<L> {
    #[must_use]
    pub fn new_folder(name: &str, owner: &str, permissions: PermissionSet) -> Self {
        Self::new(
            name,
            owner,
            permissions,
            DraftKind::Folder(FolderDraft::default()),
        )
    }

    #[must_use]
    pub fn new_file(
        name: &str,
        owner: &str,
        permissions: PermissionSet,
        mut data: FileData,
    ) -> Self {
        if data.kind == greyhack_behaviour::FileKind::Binary
            && data.command.is_none()
            && data.command_name.is_empty()
        {
            // Grey Hack `Archivo` names an unconfigured binary after its file.
            name.clone_into(&mut data.command_name);
        }

        Self::new(name, owner, permissions, DraftKind::File(data))
    }

    fn new(name: &str, owner: &str, permissions: PermissionSet, kind: DraftKind) -> Self {
        Self {
            name: name.to_owned(),
            parent: None,
            owner: owner.to_owned(),
            group: owner.to_owned(),
            permissions,
            symlink: String::new(),
            is_protected: false,
            timestamp: 0,
            kind,
            library: None,
        }
    }

    #[must_use]
    pub fn is_folder(&self) -> bool {
        self.permissions.is_folder()
    }

    #[must_use]
    pub fn is_symlink(&self) -> bool {
        !self.symlink.is_empty()
    }

    #[must_use]
    pub fn data(&self) -> Option<&FileData> {
        match &self.kind {
            DraftKind::File(data) => Some(data),
            DraftKind::Folder(_) => None,
        }
    }

    pub fn data_mut(&mut self) -> Option<&mut FileData> {
        match &mut self.kind {
            DraftKind::File(data) => Some(data),
            DraftKind::Folder(_) => None,
        }
    }

    #[must_use]
    pub fn library(&self) -> Option<&L> {
        self.library.as_deref()
    }
}

/// IDs are draft indexes, not database row IDs.
#[derive(Debug, Clone, PartialEq)]
pub struct FileSystemDraft<L = Library> {
    nodes: Vec<Option<NodeDraft<L>>>,
    absolute_dates: bool,
}

impl<L> Default for FileSystemDraft<L> {
    fn default() -> Self {
        Self::new()
    }
}

impl<L> FileSystemDraft<L> {
    const ROOT: NodeId = NodeId(0);

    #[must_use]
    pub fn new() -> Self {
        let mut root = NodeDraft::new_folder(
            ROOT,
            greyhack_behaviour::ROOT_USER,
            PermissionSet::parse("drwxr-xr-x").expect("a valid permission set"),
        );

        root.timestamp = greyhack_behaviour::parse_date(greyhack_behaviour::START_DATE)
            .saturating_sub(greyhack_behaviour::SECONDS_PER_DAY);

        Self {
            nodes: vec![Some(root)],
            absolute_dates: false,
        }
    }

    /// Insertion does not shift dates by the template clone's per-computer offset (`XmlGlobal.CloneTemplate`).
    #[must_use]
    pub fn with_absolute_dates(mut self) -> Self {
        self.absolute_dates = true;

        self
    }

    #[must_use]
    pub fn has_absolute_dates(&self) -> bool {
        self.absolute_dates
    }

    #[must_use]
    pub fn root(&self) -> NodeId {
        Self::ROOT
    }

    #[must_use]
    pub fn node(&self, id: NodeId) -> &NodeDraft<L> {
        self.nodes[id.0 as usize].as_ref().expect("a live node")
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut NodeDraft<L> {
        self.nodes[id.0 as usize].as_mut().expect("a live node")
    }

    fn folder_lists(&self, id: NodeId) -> Option<&FolderDraft> {
        match &self.node(id).kind {
            DraftKind::Folder(folder) => Some(folder),
            DraftKind::File(_) => None,
        }
    }

    fn folder_lists_mut(&mut self, id: NodeId) -> Option<&mut FolderDraft> {
        match &mut self.node_mut(id).kind {
            DraftKind::Folder(folder) => Some(folder),
            DraftKind::File(_) => None,
        }
    }

    #[must_use]
    pub fn folders(&self, id: NodeId) -> &[NodeId] {
        self.folder_lists(id).map_or(&[], |folder| &folder.folders)
    }

    #[must_use]
    pub fn files(&self, id: NodeId) -> &[NodeId] {
        self.folder_lists(id).map_or(&[], |folder| &folder.files)
    }

    #[must_use]
    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        [self.folders(id), self.files(id)].concat()
    }

    fn find_child(&self, folder: NodeId, name: &str) -> Option<NodeId> {
        self.children(folder)
            .into_iter()
            .find(|child| self.node(*child).name == name)
    }

    #[must_use]
    pub fn has_child(&self, folder: NodeId, name: &str) -> bool {
        self.find_child(folder, name).is_some()
    }

    #[must_use]
    pub fn path(&self, id: NodeId) -> String {
        let mut names = Vec::new();
        let mut current = Some(id);

        while let Some(node) = current.filter(|node| *node != Self::ROOT) {
            names.push(self.node(node).name.as_str());
            current = self.node(node).parent;
        }

        names.reverse();

        format!("/{}", names.join("/"))
    }

    #[must_use]
    pub fn find_folder(&self, path: &str, follow: bool) -> Option<NodeId> {
        self.find_folder_from(path, Self::ROOT, follow, 0)
    }

    fn find_folder_from(
        &self,
        path: &str,
        start: NodeId,
        follow: bool,
        links: u32,
    ) -> Option<NodeId> {
        if path.is_empty() {
            return None;
        }

        if path == ROOT {
            return Some(Self::ROOT);
        }

        let segments = path::split(path)?;
        let segment_folder = self
            .folders(start)
            .iter()
            .copied()
            .find(|folder| self.node(*folder).name == segments[0])?;

        if segments.len() > 1 {
            let remainder = format!("/{}", segments[1..].join("/"));

            return self.find_folder_from(&remainder, segment_folder, follow, links);
        }

        let node = self.node(segment_folder);

        if !follow || !node.is_symlink() {
            return Some(segment_folder);
        }

        if node.symlink == self.path(segment_folder) || links > MAX_SYMLINKS {
            return None;
        }

        if self.find_folder(&node.symlink, false).is_none() {
            return Some(segment_folder);
        }

        self.find_folder_from(&node.symlink, Self::ROOT, true, links + 1)
    }

    #[must_use]
    pub fn find_file(&self, path: &str, follow: bool) -> Option<NodeId> {
        self.find_file_at(path, follow, 0)
    }

    fn find_file_at(&self, path: &str, follow: bool, links: u32) -> Option<NodeId> {
        if path.is_empty() {
            return None;
        }

        let folder = self.find_folder(path::parent(path), true)?;
        let name = path::file_name(path);
        let file_id = self
            .files(folder)
            .iter()
            .copied()
            .find(|file| self.node(*file).name == name)?;
        let node = self.node(file_id);

        if !follow || !node.is_symlink() {
            return Some(file_id);
        }

        if node.symlink == self.path(file_id) || links > MAX_SYMLINKS {
            return None;
        }

        if self.find_file(&node.symlink, false).is_none() {
            return Some(file_id);
        }

        self.find_file_at(&node.symlink, true, links + 1)
    }

    #[must_use]
    pub fn find_library(&self, path: &str, follow: bool) -> Option<&L> {
        self.node(self.find_file(path, follow)?).library()
    }

    pub fn add(&mut self, folder: NodeId, mut node: NodeDraft<L>) -> NodeId {
        if let Some(same_name_child) = self.find_child(folder, &node.name) {
            self.remove(same_name_child);
        }

        node.parent = Some(folder);

        if node.timestamp == 0 && self.node(folder).timestamp != 0 {
            node.timestamp = greyhack_behaviour::derive_template_timestamp(
                self.node(folder).timestamp,
                &node.name,
            );
        }

        let is_folder = node.is_folder();
        let id = NodeId(u32::try_from(self.nodes.len()).expect("fewer than 2^32 nodes"));

        self.nodes.push(Some(node));

        let lists = self.folder_lists_mut(folder).expect("adding into a folder");

        if is_folder {
            lists.folders.push(id);
        } else {
            lists.files.push(id);
        }

        id
    }

    pub fn rename_owner(&mut self, old: &str, new: &str) {
        for node in self.nodes.iter_mut().flatten() {
            if node.owner == old {
                new.clone_into(&mut node.owner);
            }

            if node.group == old {
                new.clone_into(&mut node.group);
            }
        }
    }

    pub fn remove(&mut self, id: NodeId) -> bool {
        let Some(parent) = self.nodes[id.0 as usize]
            .as_ref()
            .and_then(|node| node.parent)
        else {
            return false;
        };

        if let Some(lists) = self.folder_lists_mut(parent) {
            lists.folders.retain(|child| *child != id);
            lists.files.retain(|child| *child != id);
        }

        let mut node_stack = vec![id];

        while let Some(node) = node_stack.pop() {
            node_stack.extend(self.children(node));

            self.nodes[node.0 as usize] = None;
        }

        true
    }
}
