-- Atmen: Alles pulsiert sanft in einer Farbe. Farbton unten ändern (0 = rot, 0.33 = grün, 0.6 = blau, 0.75 = lila).
local FARBTON = 0.75
local t = 0

function on_tick(dt)
  t = t + dt
  local v = (math.sin(t * 2) + 1) / 2
  leds.fill(color.hsv(FARBTON, 1, 0.08 + 0.92 * v))
  mouse.set(1, color.hsv(FARBTON, 1, 0.08 + 0.92 * v))
  mouse.set(2, color.hsv(FARBTON, 1, 0.08 + 0.92 * v))
end
