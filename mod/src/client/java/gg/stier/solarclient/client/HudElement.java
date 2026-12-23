package gg.stier.solarclient.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;

/** A HUD element the editor can move. */
public enum HudElement {
	BOSSBAR("bossbar", "Boss bar"),
	SCOREBOARD("scoreboard", "Scoreboard"),
	SOLAR("solar", "Solar HUD");

	public record Box(int x, int y, int w, int h) {}

	public final String key;
	public final String label;

	HudElement(String key, String label) {
		this.key = key;
		this.label = label;
	}

	public int[] offset() {
		return SolarConfig.get().offset(key);
	}

	/** Where the element sits without any offset, sized to match what the preview draws. */
	public Box base(int sw, int sh) {
		Font font = Minecraft.getInstance().font;
		return switch (this) {
			// bar at y=12 (5 tall), name 9 above it
			case BOSSBAR -> new Box(sw / 2 - 91, 3, 182, 14);
			case SCOREBOARD -> {
				int w = HudPreview.scoreboardWidth(font) + 7;
				int rows = HudPreview.SCORE_ROWS.length;
				int h = rows * 9 + 10;
				// vanilla: bottom = height/2 + rows*9/3, right edge at width-1
				int bottom = sh / 2 + rows * 9 / 3;
				yield new Box(sw - w - 1, bottom - rows * 9 - 10, w, h);
			}
			case SOLAR -> {
				int[] s = SolarHud.size(font);
				yield new Box(SolarHud.ORIGIN_X, SolarHud.ORIGIN_Y, s[0], s[1]);
			}
		};
	}

	/** Base box moved by the saved offset. */
	public Box box(int sw, int sh) {
		Box b = base(sw, sh);
		int[] o = offset();
		return new Box(b.x + o[0], b.y + o[1], b.w, b.h);
	}
}
