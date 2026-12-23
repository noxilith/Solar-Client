package gg.stier.solarclient.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/** The HUD editor: drag the boss bar, scoreboard and Solar HUD around; open the Mods screen from the middle. */
public class SolarEditScreen extends Screen implements SolarStyled {
	private static final Identifier SUN = Identifier.fromNamespaceAndPath("solarclient", "textures/gui/solar.png");
	static final Style FONT = Style.EMPTY.withFont(new FontDescription.Resource(Identifier.fromNamespaceAndPath("solarclient", "glass")));

	private final Screen parent;
	private HudElement dragging;

	public SolarEditScreen(Screen parent) {
		super(Component.literal("Solar Client"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		int cx = this.width / 2;
		int cy = this.height / 2;
		this.addRenderableWidget(Button.builder(Component.literal("Mods"), b -> this.minecraft.gui.setScreen(new SolarModsScreen(this)))
				.bounds(cx - 50, cy + 30, 100, 20).build());
	}

	@Override
	public void onClose() {
		SolarConfig.get().save();
		this.minecraft.gui.setScreen(this.parent);
	}

	private HudElement.Box box(HudElement e) {
		return e.box(this.width, this.height);
	}

	private static final int SNAP = 6;
	private static final int MARGIN = 4;

	private double grabX;
	private double grabY;
	private int guideX = -1;
	private int guideY = -1;

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float a) {
		super.extractRenderState(g, mouseX, mouseY, a);
		int cx = this.width / 2;
		int cy = this.height / 2;

		// the elements: a real-looking preview of each, outlined; the one being dragged goes on top
		HudElement[] all = HudElement.values();
		for (int pass = 0; pass < 2; pass++) {
			for (HudElement e : all) {
				if ((e == dragging) != (pass == 1)) continue;
				HudElement.Box b = box(e);
				switch (e) {
					case BOSSBAR -> HudPreview.boss(g, this.font, b.x(), b.y());
					case SCOREBOARD -> HudPreview.scoreboard(g, this.font, b.x(), b.y());
					case SOLAR -> SolarHud.drawPreview(g, b.x(), b.y());
				}
				boolean active = e == dragging;
				boolean hover = dragging == null && mouseX >= b.x() && mouseX < b.x() + b.w() && mouseY >= b.y() && mouseY < b.y() + b.h();
				int line = active ? 0xFFFFAB2E : hover ? 0xCCFFFFFF : 0x66FFFFFF;
				int x0 = b.x() - 1;
				int y0 = b.y() - 1;
				int x1 = b.x() + b.w() + 1;
				int y1 = b.y() + b.h() + 1;
				g.fill(x0, y0, x1, y0 + 1, line);
				g.fill(x0, y1 - 1, x1, y1, line);
				g.fill(x0, y0, x0 + 1, y1, line);
				g.fill(x1 - 1, y0, x1, y1, line);
			}
		}

		// snap guides while dragging
		if (dragging != null) {
			if (guideX >= 0) g.fill(guideX, 0, guideX + 1, this.height, 0xAAFFAB2E);
			if (guideY >= 0) g.fill(0, guideY, this.width, guideY + 1, 0xAAFFAB2E);
		}

		// the middle: logo, name, then the Mods button (a widget)
		g.blit(RenderPipelines.GUI_TEXTURED, SUN, cx - 32, cy - 76, 0.0F, 0.0F, 64, 64, 128, 128, 128, 128);
		g.pose().pushMatrix();
		g.pose().translate(cx, cy - 6);
		g.pose().scale(1.5F, 1.5F);
		g.centeredText(this.font, Component.literal("Solar Client").withStyle(FONT), 0, 0, 0xFFFFFFFF);
		g.pose().popMatrix();
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
		if (super.mouseClicked(event, doubleClick)) return true;
		if (event.button() != 0) return false;
		HudElement[] all = HudElement.values();
		for (int i = all.length - 1; i >= 0; i--) {
			HudElement e = all[i];
			HudElement.Box b = box(e);
			if (event.x() >= b.x() && event.x() < b.x() + b.w() && event.y() >= b.y() && event.y() < b.y() + b.h()) {
				dragging = e;
				grabX = event.x() - b.x();
				grabY = event.y() - b.y();
				guideX = guideY = -1;
				return true;
			}
		}
		return false;
	}

	/** Pulls v to the nearest target within SNAP; returns {value, guideCoordinate} (guide -1 when nothing snapped). */
	private static int[] snap(int v, int[][] targets) {
		int best = SNAP + 1;
		int[] out = {v, -1};
		for (int[] t : targets) {
			int d = Math.abs(v - t[0]);
			if (d < best) {
				best = d;
				out = new int[] {t[0], t[1]};
			}
		}
		return out;
	}

	@Override
	public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
		if (dragging == null) return super.mouseDragged(event, dx, dy);
		HudElement.Box cur = box(dragging);
		int w = cur.w();
		int h = cur.h();
		int rawX = (int) Math.round(event.x() - grabX);
		int rawY = (int) Math.round(event.y() - grabY);

		// snap points: {box position, where to draw the guide line}
		java.util.List<int[]> xs = new java.util.ArrayList<>();
		java.util.List<int[]> ys = new java.util.ArrayList<>();
		xs.add(new int[] {0, 0});
		xs.add(new int[] {MARGIN, MARGIN});
		xs.add(new int[] {this.width - w, this.width - 1});
		xs.add(new int[] {this.width - w - MARGIN, this.width - MARGIN - 1});
		xs.add(new int[] {(this.width - w) / 2, this.width / 2});
		ys.add(new int[] {0, 0});
		ys.add(new int[] {MARGIN, MARGIN});
		ys.add(new int[] {this.height - h, this.height - 1});
		ys.add(new int[] {this.height - h - MARGIN, this.height - MARGIN - 1});
		ys.add(new int[] {(this.height - h) / 2, this.height / 2});
		for (HudElement o : HudElement.values()) {
			if (o == dragging) continue;
			HudElement.Box ob = box(o);
			xs.add(new int[] {ob.x(), ob.x()});
			xs.add(new int[] {ob.x() + ob.w() - w, ob.x() + ob.w()});
			xs.add(new int[] {ob.x() + (ob.w() - w) / 2, ob.x() + ob.w() / 2});
			xs.add(new int[] {ob.x() + ob.w() + MARGIN, ob.x() + ob.w() + MARGIN});
			xs.add(new int[] {ob.x() - w - MARGIN, ob.x() - MARGIN});
			ys.add(new int[] {ob.y(), ob.y()});
			ys.add(new int[] {ob.y() + ob.h() - h, ob.y() + ob.h()});
			ys.add(new int[] {ob.y() + (ob.h() - h) / 2, ob.y() + ob.h() / 2});
			ys.add(new int[] {ob.y() + ob.h() + MARGIN, ob.y() + ob.h() + MARGIN});
			ys.add(new int[] {ob.y() - h - MARGIN, ob.y() - MARGIN});
		}
		int[] sx = snap(rawX, xs.toArray(new int[0][]));
		int[] sy = snap(rawY, ys.toArray(new int[0][]));
		guideX = sx[1];
		guideY = sy[1];

		int nx = Math.max(0, Math.min(this.width - w, sx[0]));
		int ny = Math.max(0, Math.min(this.height - h, sy[0]));
		HudElement.Box base = dragging.base(this.width, this.height);
		int[] off = dragging.offset();
		off[0] = nx - base.x();
		off[1] = ny - base.y();
		return true;
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent event) {
		if (dragging != null) {
			dragging = null;
			guideX = guideY = -1;
			SolarConfig.get().save();
			return true;
		}
		return super.mouseReleased(event);
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
		// Right Shift closes it again, like it opened it
		if (event.key() == 344) {
			this.onClose();
			return true;
		}
		return super.keyPressed(event);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
