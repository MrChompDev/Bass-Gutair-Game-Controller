"""Quick audio device/probe utility.

Run before G0 bench to confirm mic device, sample rate support, and levels.
"""

from __future__ import annotations


def main() -> int:
    try:
        import sounddevice as sd
    except Exception as e:
        print(f"sounddevice not available: {e}")
        return 1

    print("=== Audio devices ===")
    print(sd.query_devices())
    print("\n=== Default device ===")
    print(sd.default.device)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
