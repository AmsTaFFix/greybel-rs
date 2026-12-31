use greyhack_behaviour::SmartApplianceSettings;
use greyhack_world_core::{Computer, ComputerId, Result};

const RECOVERY_SECONDS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionLoss {
    ComputerUnavailable,
    NoInternet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplianceFailure {
    ComputerUnavailable,
    NoInternet,
    Malfunction,
    SettingsLock,
    InvalidSettings,
    AlarmWarning,
}

impl From<ConnectionLoss> for ApplianceFailure {
    fn from(failure: ConnectionLoss) -> Self {
        match failure {
            ConnectionLoss::ComputerUnavailable => Self::ComputerUnavailable,
            ConnectionLoss::NoInternet => Self::NoInternet,
        }
    }
}

impl ApplianceService {
    pub async fn smart_settings(
        &self,
        computer: ComputerId,
    ) -> Result<Option<SmartApplianceSettings>> {
        self.smart_devices.smart_settings(computer).await
    }

    pub async fn save_smart_settings(
        &self,
        computer: ComputerId,
        settings: Option<&SmartApplianceSettings>,
    ) -> Result<()> {
        self.smart_devices
            .set_smart_settings(computer, settings)
            .await
    }

    pub async fn resolve_connected_computer(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<Computer, ConnectionLoss>> {
        let Some(device) = self.networks.topology.find_computer(computer).await? else {
            return Ok(Err(ConnectionLoss::ComputerUnavailable));
        };

        if device.router.is_none() {
            return Ok(Err(ConnectionLoss::NoInternet));
        }

        Ok(Ok(device))
    }

    pub async fn enable_smart_appliance(
        &self,
        computer: ComputerId,
        settings: &SmartApplianceSettings,
    ) -> Result<bool> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(false);
        }

        self.smart_devices
            .set_smart_settings(computer, Some(settings))
            .await?;

        Ok(true)
    }

    pub async fn appliance_model(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<String, ApplianceFailure>> {
        Ok(self
            .resolve_usable_appliance(computer)
            .await?
            .map(|settings| settings.model))
    }

    #[expect(
        clippy::float_cmp,
        reason = "SmartApplianceIntrinsics.override_settings compares settings with double.Equals on ValNumber.DoubleValue()"
    )]
    pub async fn override_appliance(
        &self,
        computer: ComputerId,
        power: f64,
        temperature: f64,
    ) -> Result<std::result::Result<(), ApplianceFailure>> {
        let mut settings = match self.resolve_usable_appliance(computer).await? {
            Ok(settings) => settings,
            Err(failure) => return Ok(Err(failure)),
        };

        if power != f64::from(settings.required_power)
            || temperature != f64::from(settings.required_temperature)
        {
            return Ok(Err(ApplianceFailure::InvalidSettings));
        }

        if !settings.override_enabled {
            return Ok(Err(ApplianceFailure::SettingsLock));
        }

        settings.power = settings.required_power;
        settings.temperature = settings.required_temperature;
        self.smart_devices
            .set_smart_settings(computer, Some(&settings))
            .await?;

        if settings.alarm {
            return Ok(Err(ApplianceFailure::AlarmWarning));
        }

        self.trigger_accident(computer).await?;

        Ok(Ok(()))
    }

    pub async fn set_appliance_alarm(
        &self,
        computer: ComputerId,
        enable_flag: bool,
    ) -> Result<std::result::Result<(), ApplianceFailure>> {
        let mut settings = match self.resolve_usable_appliance(computer).await? {
            Ok(settings) => settings,
            Err(failure) => return Ok(Err(failure)),
        };

        if !settings.override_enabled {
            return Ok(Err(ApplianceFailure::SettingsLock));
        }

        settings.alarm = enable_flag;
        self.smart_devices
            .set_smart_settings(computer, Some(&settings))
            .await?;
        self.trigger_accident(computer).await?;

        Ok(Ok(()))
    }
}

impl ApplianceService {
    pub async fn resolve_usable_appliance(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<SmartApplianceSettings, ApplianceFailure>> {
        let Some(settings) = self.smart_settings(computer).await? else {
            return Ok(Err(ApplianceFailure::ComputerUnavailable));
        };

        if let Err(failure) = self.resolve_connected_computer(computer).await? {
            return Ok(Err(failure.into()));
        }

        if settings.is_in_recovery(self.world.time_seconds()) {
            return Ok(Err(ApplianceFailure::Malfunction));
        }

        Ok(Ok(settings))
    }

    pub async fn trigger_accident(&self, computer: ComputerId) -> Result<()> {
        let Some(mut settings) = self.smart_settings(computer).await? else {
            return Ok(());
        };

        if settings.alarm || !settings.has_required_values() {
            return Ok(());
        }

        self.schedules.kill_npcs_at_appliance(computer).await?;
        settings.break_until(self.world.time_seconds() + RECOVERY_SECONDS);
        self.smart_devices
            .set_smart_settings(computer, Some(&settings))
            .await?;

        Ok(())
    }
}

pub struct ApplianceService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) smart_devices: std::rc::Rc<crate::storage::SmartDeviceRepository>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) schedules: greyhack_world_modules::Dep<greyhack_world_npcs::ScheduleService>,
}

impl ApplianceService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        smart_devices: std::rc::Rc<crate::storage::SmartDeviceRepository>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
        schedules: greyhack_world_modules::Dep<greyhack_world_npcs::ScheduleService>,
    ) -> Self {
        Self {
            world: world.clone(),
            smart_devices,
            networks,
            schedules,
        }
    }
}
