use crate::Rng;

const GPU_DAMAGED_HEALTH: f32 = 5.0;
const GPU_UNRELIABLE_HEALTH: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuFault {
    LowHealth,
    SelfTest,
}

#[expect(
    clippy::cast_precision_loss,
    reason = "SubWalletIntrinsics.mining converts the random percentage to a C# float"
)]
pub fn check_gpu(rng: &mut Rng, health: f32) -> Option<GpuFault> {
    if health < GPU_DAMAGED_HEALTH {
        return Some(GpuFault::LowHealth);
    }

    if health < GPU_UNRELIABLE_HEALTH && (rng.next_u64() % 101) as f32 > health {
        return Some(GpuFault::SelfTest);
    }

    None
}

#[must_use]
pub fn generate_interface_names(wifi: impl IntoIterator<Item = bool>) -> Vec<String> {
    let (mut ethernet, mut wireless) = (0, 0);

    wifi.into_iter()
        .map(|wifi| {
            let (prefix, count) = if wifi {
                ("wlan", &mut wireless)
            } else {
                ("eth", &mut ethernet)
            };

            *count += 1;

            format!("{prefix}{}", *count - 1)
        })
        .collect()
}

define_enum! {
    pub enum HardwareKind {
        HardDisk = 0,
        Cpu = 1,
        PowerSupply = 2,
        Motherboard = 3,
        Ram = 4,
        NetCard = 5,
        Gpu = 6,
    }
}
