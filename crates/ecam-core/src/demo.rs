//! Canned snapshots for tests, previews and the wallpaper's demo setting.

use crate::snapshot::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demo {
    Normal,
    Caution,
    Warning,
}

pub fn snapshot(kind: Demo) -> Snapshot {
    const GIB: u64 = 1024 * 1024;
    let disk = |name: &str, used_gib: f32, total_gib: f32| Disk {
        name: name.into(),
        used_gib,
        total_gib,
        percent: (used_gib * 100.0 / total_gib).round(),
    };
    let mut s = Snapshot {
        cpu_load: 6.0,
        cpu_temp: Some(38.0),
        cpu_temp_limit: 100.0,
        cpu_mhz: Some(2700),
        cpu_max_mhz: Some(4500),
        cores: cores([38.0, 37.0, 36.0, 36.0], [12.0, 4.0, 9.0, 0.0, 3.0, 21.0, 6.0, 2.0]),
        gpus: vec![
            Gpu { vendor: "NVIDIA", discrete: true, ..Gpu::default() },
            Gpu { vendor: "INTEL", on: true, load: Some(4.0), mhz: Some(400), ..Gpu::default() },
        ],
        fans: vec![Some(0), Some(0)],
        fan_scales: vec![6000, 6000],
        mem_used_kib: 26 * GIB / 10,
        mem_total_kib: 148 * GIB / 10,
        swap_total_kib: 148 * GIB / 10,
        zram: Some(Zram { used_kib: 0, total_kib: 148 * GIB / 10, ram_kib: 0, ratio: 0.0 }),
        battery: Some(Battery {
            percent: 93,
            energy_wh: 38.0,
            full_wh: 41.1,
            design_wh: 52.5,
            volts: 11.5,
            watts: 16.0,
            charge: Charge::Discharging,
        }),
        ac_online: Some(false),
        backlight: Some(90),
        disks: vec![disk("ROOT", 117.0, 359.0), disk("DATASTORE0", 396.0, 916.0)],
        pressure: Some([0.1, 0.8, 0.0]),
        nets: vec![
            Net { name: "WLO1".into(), up: true, wireless: true },
            Net { name: "ENO1".into(), up: false, wireless: false },
        ],
        rx_bps: 12_000,
        tx_bps: 3_000,
        nvme_temp: Some(36.0),
        pch_temp: Some(29.0),
        bluetooth: true,
        profile: Some(Profile::Balanced),
        uptime_min: 3,
        clock: (21, 34),
        seconds: Some(56),
        date: (5, 18, 11),
        vpn: true,
        notices: Notices { messages: 2, mail: 5, other: 1, do_not_disturb: false },
        ..Snapshot::default()
    };
    match kind {
        Demo::Normal => {}
        Demo::Caution => {
            let b = s.battery.as_mut().expect("set above");
            (b.percent, b.energy_wh, b.volts, b.watts) = (14, 5.7, 10.9, 22.0);
            (s.cpu_load, s.cpu_temp, s.cpu_mhz) = (31.0, Some(52.0), Some(3400));
            s.fans = vec![Some(2300), Some(0)];
            s.mem_used_kib = 61 * GIB / 10;
            s.failed_units = vec!["cups.service".into()];
            s.uptime_min = 161;
        }
        Demo::Warning => {
            let b = s.battery.as_mut().expect("set above");
            (b.percent, b.energy_wh, b.volts, b.watts) = (100, 41.1, 12.6, 0.0);
            b.charge = Charge::Idle;
            s.ac_online = Some(true);
            (s.cpu_load, s.cpu_temp, s.cpu_mhz) = (97.0, Some(98.0), Some(1900));
            s.cores = cores([98.0, 97.0, 96.0, 93.0], [100.0, 99.0, 97.0, 92.0, 100.0, 98.0, 96.0, 94.0]);
            s.throttling = true;
            s.gpus[0] = Gpu { on: true, load: Some(64.0), temp: Some(86.0), mhz: Some(1600), ..s.gpus[0] };
            s.fans = vec![Some(5400), Some(0)];
            s.mem_used_kib = 135 * GIB / 10;
            s.swap_used_kib = 21 * GIB / 10;
            s.zram = s.zram.map(|z| Zram { used_kib: 21 * GIB / 10, ram_kib: 6 * GIB / 10, ratio: 3.5, ..z });
            s.pressure = Some([42.0, 6.1, 2.0]);
            s.profile = Some(Profile::Performance);
            s.uptime_min = 312;
        }
    }
    s
}

/// Four cores; the second threads come after all first ones, as on Intel.
fn cores(temps: [f32; 4], loads: [f32; 8]) -> Vec<Core> {
    let thread = |i: usize| Some(Thread { id: i as u16, load: loads[i] });
    (0..4).map(|i| Core { id: i as u16, temp: Some(temps[i]), threads: [thread(i), thread(i + 4)] }).collect()
}
