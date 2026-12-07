"""Print available MIDI ports and incoming messages for pedal mapping."""

from __future__ import annotations

import time


def main() -> int:
    try:
        import rtmidi
    except Exception as e:
        print(f"python-rtmidi not available: {e}")
        return 1

    midiin = rtmidi.MidiIn()
    ports = midiin.get_ports()
    if not ports:
        print("No MIDI ports found.")
        return 1

    for i, name in enumerate(ports):
        print(f"[{i}] {name}")

    print("\nListening on port 0... Ctrl+C to stop")
    midiin.open_port(0)
    midiin.set_callback(lambda evt, _: print(evt))
    midiin.ignore_types(sysex=False, timing=True, active_sense=True)
    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    finally:
        midiin.close_port()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
