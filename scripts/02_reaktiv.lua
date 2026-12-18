-- Reaktiv: Gedrückte Tasten glühen orange auf und verblassen danach langsam zu dunklem Blau.
local heat = {}

function on_tick(dt)
  for _, key in ipairs(leds.keys()) do
    local h = heat[key] or 0
    if keyboard.is_down(key) then h = 1 else h = math.max(0, h - dt * 1.5) end
    heat[key] = h
    leds.set(key, color.hsv(0.62 - 0.55 * h, 1, 0.12 + 0.88 * h))
  end
end
