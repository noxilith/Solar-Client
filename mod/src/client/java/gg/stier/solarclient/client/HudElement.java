package gg.stier.solarclient.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;

/** A HUD element the editor can move. */
public enum HudElement {
	BOSSBAR("bossbar", "Boss bar"),
	SCOREBOARD("scoreboard", "Scoreboard"),
	FPS("fps", "FPS"),
	COORDS("coords", "Coordinates"),
	PING("ping", "Ping"),
	STATE("state", "Movement");

	public record Box(int x, int y, int w, int h) {}

	public final String key;
	public final String label;

	HudElement(String key, String label) {
		this.key = key;
		this.label = label;
	}

	/** The four Solar HUD elements have a backdrop; the vanilla boss bar and scoreboard do not. */
	public boolean hasBackdrop() {
		return this != BOSSBAR && this != SCOREBOARD;
	}

	public float scale() {
		return SolarConfig.get().scale(key);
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
			case FPS, COORDS, PING, STATE -> {
				int[] sz = SolarHud.size(this, font);
				int index = this.ordinal() - FPS.ordinal();
				yield new Box(4, 4 + index * (sz[1] + 3), sz[0], sz[1]);
			}
		};
	}

	/** Base box moved by the saved offset. */
	public Box box(int sw, int sh) {
		Box b = base(sw, sh);
		int[] o = offset();
		float s = scale();
		int w = Math.round(b.w * s);
		return new Box(anchorX(sw, sh) + o[0], b.y + o[1], w, Math.round(b.h * s));
	}

	/** Where the left edge sits with no offset at the current scale: the boss bar stays centred and the scoreboard keeps its right edge. */
	public int anchorX(int sw, int sh) {
		Box b = base(sw, sh);
		int w = Math.round(b.w * scale());
		return switch (this) {
			case BOSSBAR -> sw / 2 - w / 2;
			case SCOREBOARD -> sw - w - 1;
			default -> b.x;
		};
	}
}
