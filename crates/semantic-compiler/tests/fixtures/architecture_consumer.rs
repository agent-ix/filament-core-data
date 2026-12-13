//! Consumer compiled against the generated package, including its public exports.
use agent_ix_architecture::{Count, Flow, Flow2, Pipe, PumpAlloc, PumpOut, SysPump, TankIn};

struct Meter(i64);
impl Flow for Meter {
    fn rate(&self) -> Count {
        Count::try_new(self.0).unwrap()
    }
}
impl Flow2 for Meter {
    fn rate(&self) -> Count {
        Flow::rate(self)
    }
    fn reset(&mut self) {
        self.0 = 0;
    }
}
fn main() {
    let mut meter = Meter(3);
    assert_eq!(Flow2::rate(&meter).value, 3);
    meter.reset();
    assert_eq!(Flow::rate(&meter).value, 0);
    assert_eq!(PumpOut::DIRECTION, "out");
    assert_eq!(TankIn::DIRECTION, "in");
    assert_eq!(PumpOut::INTERFACE_TYPE, "ix://agent-ix/architecture/Flow");
    assert_eq!(PumpOut::OWNER, "ix://agent-ix/architecture/sys_pump");
    assert_eq!(SysPump::DECLARED_TYPE, "ix://agent-ix/architecture/Pump");
    assert!(SysPump::MULTIPLICITY.contains(r#""upper":1"#));
    assert_eq!(Pipe::FLOW_DIRECTION, "source-to-target");
    assert!(Pipe::SOURCE_END.contains("ix://agent-ix/architecture/pump_out"));
    assert!(Pipe::TARGET_END.contains("ix://agent-ix/architecture/tank_in"));
    assert_eq!(
        PumpAlloc::SOURCE_ELEMENT,
        "ix://agent-ix/architecture/Pump/run"
    );
    assert_eq!(PumpAlloc::TARGET_ELEMENT, PumpOut::OWNER);
}
