//! Projects. A project is a folder with a name, and it groups sessions.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::name::{self, NameError};
use crate::{ProjectId, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    /// New sessions of the project start in this folder.
    pub folder: PathBuf,
    /// When the project was added, in UTC.
    pub created_at: Timestamp,
}

/// Why a change to a project or a session is refused. Each text is a sentence for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NoSuchProject,
    NoSuchSession,
    Name(NameError),
    /// The project still has this many sessions.
    HasSessions(usize),
    /// The Master project keeps its name and its place.
    Pinned,
    /// The Master project already has its agent.
    OneMaster,
    /// The master agent keeps its name, and cannot be closed.
    Orchestrator,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchProject => write!(f, "The project does not exist any more."),
            Self::NoSuchSession => write!(f, "The agent does not exist any more."),
            Self::Name(error) => error.fmt(f),
            Self::HasSessions(1) => write!(f, "The project still has 1 agent."),
            Self::HasSessions(count) => write!(f, "The project still has {count} agents."),
            Self::Pinned => write!(f, "The Master tab cannot be renamed or removed."),
            Self::OneMaster => write!(f, "The Master tab holds one agent, and it has one."),
            Self::Orchestrator => write!(f, "The orchestrator keeps its name and its tab."),
        }
    }
}

impl std::error::Error for Refused {}

impl From<NameError> for Refused {
    fn from(error: NameError) -> Self {
        Self::Name(error)
    }
}

/// The projects, in the order of their tabs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Projects(Vec<Project>);

impl From<Vec<Project>> for Projects {
    fn from(projects: Vec<Project>) -> Self {
        Self(projects)
    }
}

impl Projects {
    pub fn list(&self) -> &[Project] {
        &self.0
    }

    pub fn get(&self, id: ProjectId) -> Option<&Project> {
        self.0.iter().find(|project| project.id == id)
    }

    /// Adds `folder` as a project, named after the folder. A folder that is
    /// already a project gives that project, so no folder is there twice.
    pub fn add(&mut self, folder: &Path) -> Project {
        if let Some(known) = self.0.iter().find(|project| project.folder == folder) {
            return known.clone();
        }
        let project = Project {
            id: ProjectId::generate(),
            name: name::for_project(folder, &self.names_without(None)),
            folder: folder.to_path_buf(),
            created_at: Timestamp::now(),
        };
        self.0.push(project.clone());
        project
    }

    /// Gives the project another name. The name of another project is refused.
    pub fn rename(&mut self, id: ProjectId, raw: &str) -> Result<Project, Refused> {
        let name = name::checked(raw, &self.names_without(Some(id)))?;
        let project = self.0.iter_mut().find(|project| project.id == id);
        let project = project.ok_or(Refused::NoSuchProject)?;
        project.name = name;
        Ok(project.clone())
    }

    /// Moves the project to the first tab.
    pub fn pin(&mut self, id: ProjectId) {
        if let Some(at) = self.0.iter().position(|project| project.id == id) {
            let project = self.0.remove(at);
            self.0.insert(0, project);
        }
    }

    /// Takes the project out of the list. The folder on disk is not touched.
    pub fn remove(&mut self, id: ProjectId) -> Option<Project> {
        let at = self.0.iter().position(|project| project.id == id)?;
        Some(self.0.remove(at))
    }

    fn names_without(&self, id: Option<ProjectId>) -> Vec<&str> {
        let others = self.0.iter().filter(|project| Some(project.id) != id);
        others.map(|project| project.name.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(projects: &Projects) -> Vec<&str> {
        projects.names_without(None)
    }

    #[test]
    fn added_projects_are_listed_in_order_with_folder_name_and_time() {
        let mut projects = Projects::default();
        let before = Timestamp::now();
        let odyn = projects.add(Path::new("/code/odyn"));
        let tablo = projects.add(Path::new("/code/tablo"));

        assert_eq!(projects.list(), [odyn.clone(), tablo.clone()]);
        assert_eq!((odyn.name.as_str(), tablo.name.as_str()), ("odyn", "tablo"));
        assert_eq!(odyn.folder, Path::new("/code/odyn"));
        assert!(before <= odyn.created_at && odyn.created_at <= Timestamp::now());
        assert_ne!(odyn.id, tablo.id);
        assert_eq!(projects.get(tablo.id), Some(&tablo));
    }

    #[test]
    fn a_folder_is_a_project_only_once() {
        let mut projects = Projects::default();
        let first = projects.add(Path::new("/code/odyn"));
        assert_eq!(projects.add(Path::new("/code/odyn/")), first);
        assert_eq!(projects.list().len(), 1);
    }

    #[test]
    fn two_folders_with_the_same_last_part_get_different_names() {
        let mut projects = Projects::default();
        for folder in ["/work/api", "/home/api", "/old/API"] {
            projects.add(Path::new(folder));
        }
        assert_eq!(names(&projects), ["api", "api-2", "API-3"]);
    }

    #[test]
    fn a_project_is_renamed_unless_another_project_has_the_name() {
        let mut projects = Projects::default();
        let odyn = projects.add(Path::new("/code/odyn"));
        let tablo = projects.add(Path::new("/code/tablo"));

        assert_eq!(
            projects.rename(odyn.id, "  Odyn app ").unwrap().name,
            "Odyn app"
        );
        // Its own name in another case is not taken.
        assert_eq!(
            projects.rename(odyn.id, "ODYN APP").unwrap().name,
            "ODYN APP"
        );
        let taken = Refused::Name(NameError::Taken("odyn app".into()));
        assert_eq!(projects.rename(tablo.id, "odyn app"), Err(taken));
        assert_eq!(
            projects.rename(tablo.id, " "),
            Err(Refused::Name(NameError::Empty))
        );
        assert_eq!(names(&projects), ["ODYN APP", "tablo"]);
        let unknown = ProjectId::generate();
        assert_eq!(projects.rename(unknown, "x"), Err(Refused::NoSuchProject));
    }

    #[test]
    fn a_removed_project_leaves_the_list_and_frees_its_name() {
        let mut projects = Projects::default();
        let odyn = projects.add(Path::new("/code/odyn"));
        let tablo = projects.add(Path::new("/code/tablo"));

        assert_eq!(projects.remove(odyn.id), Some(odyn.clone()));
        assert_eq!(projects.remove(odyn.id), None);
        assert_eq!(names(&projects), ["tablo"]);
        assert_eq!(projects.rename(tablo.id, "odyn").unwrap().name, "odyn");
    }

    #[test]
    fn the_projects_travel_as_a_json_list() {
        let mut projects = Projects::default();
        projects.add(Path::new("/code/odyn"));
        let json = serde_json::to_value(&projects).unwrap();
        assert_eq!(json[0]["name"], "odyn");
        assert_eq!(json[0]["folder"], "/code/odyn");
        assert!(json[0]["created_at"].as_str().unwrap().ends_with('Z'));
        assert_eq!(serde_json::from_value::<Projects>(json).unwrap(), projects);
    }
}
