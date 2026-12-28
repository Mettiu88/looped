//! The real MIDI ports, through midir.

use anyhow::{Result, anyhow};
use midir::{MidiInput, MidiInputConnection, MidiInputPort, MidiOutput, MidiOutputConnection};

use super::{Midi, Port, Receive};

const CLIENT_NAME: &str = "looped";

pub struct SystemMidi;

struct SystemPort {
    _input: MidiInputConnection<()>,
    output: MidiOutputConnection,
}

fn matches(port_name: Result<String, midir::PortInfoError>, name: &str) -> bool {
    port_name.is_ok_and(|port_name| port_name.to_lowercase().contains(name))
}

fn find_input(input: &MidiInput, name: &str) -> Option<MidiInputPort> {
    let mut ports = input.ports().into_iter();
    ports.find(|port| matches(input.port_name(port), name))
}

impl Midi for SystemMidi {
    fn connect(&self, name: &str, mut receive: Receive) -> Result<Option<Box<dyn Port>>> {
        let input = MidiInput::new(CLIENT_NAME)?;
        let output = MidiOutput::new(CLIENT_NAME)?;
        let mut outputs = output.ports().into_iter();
        let output_port = outputs.find(|port| matches(output.port_name(port), name));
        let (Some(input_port), Some(output_port)) = (find_input(&input, name), output_port) else {
            return Ok(None);
        };

        let receive = move |_time: u64, message: &[u8], (): &mut ()| receive(message);
        // The errors of midir hold the port, which cannot travel between threads.
        let input = input
            .connect(&input_port, "controls", receive, ())
            .map_err(|error| anyhow!("{error}"))?;
        let output = output
            .connect(&output_port, "lights")
            .map_err(|error| anyhow!("{error}"))?;
        Ok(Some(Box::new(SystemPort {
            _input: input,
            output,
        })))
    }

    fn is_present(&self, name: &str) -> bool {
        MidiInput::new(CLIENT_NAME).is_ok_and(|input| find_input(&input, name).is_some())
    }
}

impl Port for SystemPort {
    fn send(&mut self, message: &[u8]) -> Result<()> {
        Ok(self.output.send(message)?)
    }
}
