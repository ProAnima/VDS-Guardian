use guardian_core::{
    CollectServerReportError, CollectServerReportUseCase, ContainerReport, CredentialId,
    DockerContainerState, DockerHealth, DockerReport, HostPin, MAX_REPORT_CONTAINERS, ProfileId,
    ProfileStorePort, ProfileStorePortError, ServerFacts, ServerReportPort, ServerReportPortError,
    SshEndpoint, Timestamp, VdsProfile,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn report_is_stamped_and_serialized_flat() -> TestResult {
    let facts = ServerFacts {
        os: Some("Debian GNU/Linux 12 (bookworm)".to_owned()),
        uptime_seconds: Some(3_600),
        docker: DockerReport::Listed {
            containers: vec![container("web")],
        },
        ..ServerFacts::default()
    };
    let report = collect(Ok(facts))?;
    let json = serde_json::to_value(&report)?;
    assert_eq!(json["profileId"], "profile-001");
    assert_eq!(json["checkedAt"], "2026-12-15T10:00:00Z");
    assert_eq!(json["uptimeSeconds"], 3_600);
    assert_eq!(json["docker"]["state"], "listed");
    assert_eq!(json["docker"]["containers"][0]["health"], "healthy");
    assert_eq!(json["failedUnits"], serde_json::json!([]));
    Ok(())
}

#[test]
fn adapter_output_over_its_bounds_is_rejected() -> TestResult {
    let facts = ServerFacts {
        docker: DockerReport::Listed {
            containers: (0..=MAX_REPORT_CONTAINERS)
                .map(|index| container(&format!("c{index}")))
                .collect(),
        },
        ..ServerFacts::default()
    };
    assert_eq!(
        collect(Ok(facts)),
        Err(CollectServerReportError::InvalidReport)
    );
    Ok(())
}

#[test]
fn control_characters_from_the_server_are_rejected() -> TestResult {
    for hostile in ["evil\u{1b}[2J", "unit\nignore previous", ""] {
        let facts = ServerFacts {
            failed_units: vec![hostile.to_owned()],
            ..ServerFacts::default()
        };
        assert_eq!(
            collect(Ok(facts)),
            Err(CollectServerReportError::InvalidReport)
        );
    }
    Ok(())
}

#[test]
fn unknown_server_and_unreachable_server_are_typed() -> TestResult {
    let use_case_store = Store(profile()?);
    let reporter = Reporter(Ok(ServerFacts::default()));
    let missing = CollectServerReportUseCase {
        profiles: &use_case_store,
        reporter: &reporter,
    }
    .execute(&ProfileId::parse("other")?, now()?);
    assert_eq!(missing, Err(CollectServerReportError::ProfileNotFound));
    assert_eq!(
        collect(Err(ServerReportPortError::Unavailable)),
        Err(CollectServerReportError::Reporter(
            ServerReportPortError::Unavailable
        ))
    );
    Ok(())
}

fn collect(
    facts: Result<ServerFacts, ServerReportPortError>,
) -> Result<guardian_core::ServerReport, CollectServerReportError> {
    let profile = profile().map_err(|_| CollectServerReportError::ProfileNotFound)?;
    let store = Store(profile.clone());
    CollectServerReportUseCase {
        profiles: &store,
        reporter: &Reporter(facts),
    }
    .execute(
        &profile.profile_id,
        now().map_err(|_| CollectServerReportError::InvalidReport)?,
    )
}

fn now() -> Result<Timestamp, guardian_core::IdentifierError> {
    Timestamp::parse("2026-12-15T10:00:00Z")
}

fn container(name: &str) -> ContainerReport {
    ContainerReport {
        name: name.to_owned(),
        state: DockerContainerState::Running,
        health: DockerHealth::Healthy,
        status: "Up 3 days (healthy)".to_owned(),
    }
}

fn profile() -> Result<VdsProfile, Box<dyn std::error::Error>> {
    Ok(VdsProfile {
        profile_id: ProfileId::parse("profile-001")?,
        label: "Server".to_owned(),
        auth_kind: None,
        credential_id: CredentialId::parse("credential-001")?,
        endpoint: SshEndpoint {
            host: "vds.example".to_owned(),
            port: 22,
            user: "backup".to_owned(),
            host_pin: HostPin::parse("ssh-ed25519", "AAAAC3NzaC1lZDI1NTE5AQ==")?,
        },
    })
}

struct Store(VdsProfile);

impl ProfileStorePort for Store {
    fn save(&self, _: VdsProfile) -> Result<(), ProfileStorePortError> {
        Ok(())
    }
    fn get(&self, id: &ProfileId) -> Result<Option<VdsProfile>, ProfileStorePortError> {
        Ok((self.0.profile_id == *id).then(|| self.0.clone()))
    }
}

struct Reporter(Result<ServerFacts, ServerReportPortError>);

impl ServerReportPort for Reporter {
    fn collect(&self, _: &VdsProfile) -> Result<ServerFacts, ServerReportPortError> {
        self.0.clone()
    }
}
