package gg.stier.solarclient.client;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/** The HUD mods: FPS, coordinates, ping and movement state, each its own element with its own optional backdrop. */
public final class SolarHud {
	private static final int TEXT = 0xFFFFFFFF;
	private static final int BACKDROP_RGB = 0x25272C;
	private static final int PAD_X = 4;
	private static final int PAD_Y = 3;

	private SolarHud() {}

	/** Widest text each element is sized for, so a backdrop does not jitter as the numbers change. */
	private static String template(HudElement e) {
		return switch (e) {
			case FPS -> "000 FPS";
			case COORDS -> "XYZ -00000 000 -00000";
			case PING -> "000 ms";
			case STATE -> "[Crouching]";
			default -> "";
		};
	}

	private static List<String> lines(HudElement e, boolean sample) {
		Minecraft mc = Minecraft.getInstance();
		boolean real = !sample && mc.player != null;
		List<String> out = new ArrayList<>();
		switch (e) {
			case FPS -> out.add((real ? mc.getFps() : 144) + " FPS");
			case COORDS -> out.add(real ? String.format("XYZ %.0f %.0f %.0f", mc.player.getX(), mc.player.getY(), mc.player.getZ()) : "XYZ 128 64 -256");
			case PING -> {
				if (!real) {
					out.add("24 ms");
				} else {
					var conn = mc.getConnection();
					var info = conn == null ? null : conn.getPlayerInfo(mc.player.getUUID());
					if (info != null && !mc.hasSingleplayerServer()) out.add(info.getLatency() + " ms");
				}
			}
			case STATE -> {
				// one line that switches with what the player is doing
				if (!real) out.add("[Sprinting]");
				else if (mc.player.getAbilities().flying) out.add("[Flying]");
				else if (mc.player.isCrouching()) out.add("[Crouching]");
				else if (mc.player.isSprinting()) out.add("[Sprinting]");
			}
			default -> {
			}
		}
		return out;
	}

	private static int lerp(int a, int b, float t) {
		t = Math.max(0f, Math.min(1f, t));
		int ar = a >> 16 & 0xFF, ag = a >> 8 & 0xFF, ab = a & 0xFF;
		int br = b >> 16 & 0xFF, bg = b >> 8 & 0xFF, bb = b & 0xFF;
		return 0xFF000000 | Math.round(ar + (br - ar) * t) << 16 | Math.round(ag + (bg - ag) * t) << 8 | Math.round(ab + (bb - ab) * t);
	}

	private static final int YELLOW = 0xFFFFD84A;
	private static final int RED = 0xFFFF4B4B;

	/** White when things are good, then yellow, then red as they get worse. */
	private static int color(HudElement e, boolean sample) {
		Minecraft mc = Minecraft.getInstance();
		SolarConfig c = SolarConfig.get();
		if (sample || mc.player == null) return TEXT;
		if (e == HudElement.FPS && c.fpsColor) {
			int fps = mc.getFps();
			// 60+ white, 40 yellow, 20 and under red
			return fps >= 40 ? lerp(YELLOW, TEXT, (fps - 40) / 20f) : lerp(RED, YELLOW, (fps - 20) / 20f);
		}
		if (e == HudElement.PING && c.pingColor) {
			var conn = mc.getConnection();
			var info = conn == null ? null : conn.getPlayerInfo(mc.player.getUUID());
			if (info == null) return TEXT;
			int ping = info.getLatency();
			// under 60 white, 120 yellow, 200 and over red
			return ping <= 120 ? lerp(TEXT, YELLOW, (ping - 60) / 60f) : lerp(YELLOW, RED, (ping - 120) / 80f);
		}
		return TEXT;
	}

	private static boolean enabled(HudElement e) {
		SolarConfig c = SolarConfig.get();
		return switch (e) {
			case FPS -> c.fps;
			case COORDS -> c.coords;
			case PING -> c.ping;
			case STATE -> c.state;
			default -> false;
		};
	}

	private static int lineCount(HudElement e) {
		return 1;
	}

	/** Size of an element's box (backdrop included), as the editor shows it. */
	public static int[] size(HudElement e, Font font) {
		return new int[] {textWidth(font, lines(e, true)) + PAD_X * 2, boxHeight(font, lineCount(e))};
	}

	private static int textWidth(Font font, List<String> lines) {
		int w = 0;
		for (String s : lines) w = Math.max(w, font.width(s));
		return w;
	}

	private static int boxHeight(Font font, int lines) {
		return lines * (font.lineHeight + 1) + PAD_Y * 2 - 1;
	}

	private static void draw(GuiGraphicsExtractor g, HudElement e, int x, int y, boolean sample) {
		List<String> lines = lines(e, sample);
		if (lines.isEmpty()) return;
		Font font = Minecraft.getInstance().font;
		int w = textWidth(font, lines) + PAD_X * 2; // the backdrop fits what is shown
		if (SolarConfig.get().backdropOn(e.key)) {
			int alpha = Math.round(SolarConfig.get().opacity(e.key) * 255);
			if (alpha > 0) g.fill(x, y, x + w, y + boxHeight(font, lines.size()), alpha << 24 | BACKDROP_RGB);
		}
		int ty = y + PAD_Y;
		for (String s : lines) {
			g.text(font, s, x + PAD_X, ty, color(e, sample), SolarConfig.get().shadowOn(e.key));
			ty += font.lineHeight + 1;
		}
	}

	public static void drawPreview(GuiGraphicsExtractor g, HudElement e, int x, int y) {
		draw(g, e, x, y, true);
	}

	public static void drawHud(GuiGraphicsExtractor g) {
		Minecraft mc = Minecraft.getInstance();
		if (mc.player == null || mc.getDebugOverlay().showDebugScreen()) return;
		if (mc.gui.screen() instanceof SolarEditScreen) return; // the editor draws its own preview
		for (HudElement e : HudElement.values()) {
			if (e == HudElement.BOSSBAR || e == HudElement.SCOREBOARD || !enabled(e)) continue;
			HudElement.Box b = e.box(mc.getWindow().getGuiScaledWidth(), mc.getWindow().getGuiScaledHeight());
			g.pose().pushMatrix();
			g.pose().translate(b.x(), b.y());
			g.pose().scale(e.scale(), e.scale());
			draw(g, e, 0, 0, false);
			g.pose().popMatrix();
		}
	}
}
