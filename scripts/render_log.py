"""Check for missing GPU pipelines even if Bevy completed its screenshot."""

import re


def check_renderer(lines):
    # Bevy can carry on drawing the sky and HUD after a material fails.
    # Allow software-adapter warnings, including expected window-manager noise.
    for line in lines:
        plain = re.sub(r"\x1b\[[0-9;]*m", "", line).lower()
        if any(token in plain for token in (
            "failed to process shader", "failed to compile shader",
            "error bevy_render::", "error bevy_shader::", "wgpu validation error",
        )):
            raise RuntimeError(f"Invalid native render. {line}")
