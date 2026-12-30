//! Windows.Gaming.Input handles raw gamepads without repeated legacy joystick opens.
use windows::Gaming::Input::{GameControllerSwitchPosition as Switch, RawGameController as Device};
#[derive(Default)]
pub struct Controllers {
    next: u64,
    devices: Vec<Pad>,
}
struct Pad {
    device: Device,
    buttons: Vec<bool>,
    hats: Vec<Switch>,
    axes: Vec<f64>,
    last: Vec<f64>,
    first: bool,
}
impl Pad {
    fn new(device: Device) -> Option<Self> {
        let b = device.ButtonCount().ok()?.clamp(0, 1024) as usize;
        let h = device.SwitchCount().ok()?.clamp(0, 128) as usize;
        let a = device.AxisCount().ok()?.clamp(0, 256) as usize;
        Some(Self {
            device,
            buttons: vec![false; b],
            hats: vec![Switch::Center; h],
            axes: vec![0.; a],
            last: vec![0.; a],
            first: true,
        })
    }
    fn read(&mut self) -> bool {
        if self
            .device
            .GetCurrentReading(&mut self.buttons, &mut self.hats, &mut self.axes)
            .is_err()
        {
            return false;
        }
        let change = self
            .axes
            .iter()
            .zip(&self.last)
            .any(|(v, w)| (v - w).abs() > 0.075);
        let pressed = self.first
            || change
            || self.buttons.contains(&true)
            || self.hats.iter().any(|h| *h != Switch::Center);
        if change || self.first {
            self.last.copy_from_slice(&self.axes);
        }
        self.first = false;
        pressed
    }
}
impl Controllers {
    pub fn poll(&mut self, now: u64) -> bool {
        if now >= self.next {
            self.next = now + 5000;
            if let Ok(list) = Device::RawGameControllers() {
                if let Ok(n) = list.Size() {
                    let mut current = Vec::with_capacity(n as usize);
                    for i in 0..n {
                        if let Ok(device) = list.GetAt(i) {
                            if let Some(k) =
                                self.devices.iter().position(|item| item.device == device)
                            {
                                current.push(self.devices.swap_remove(k))
                            } else if let Some(p) = Pad::new(device) {
                                current.push(p)
                            }
                        }
                    }
                    self.devices = current;
                }
            }
        }
        let mut any = false;
        for p in &mut self.devices {
            any |= p.read();
        }
        any
    }
}
