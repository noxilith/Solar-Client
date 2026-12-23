package gg.stier.solarclient.client;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** Switches for the built-in features. */
public class SolarModsScreen extends Screen implements SolarStyled {
	private final Screen parent;

	public SolarModsScreen(Screen parent) {
		super(Component.literal("Mods"));
		this.parent = parent;
	}

	private static Component label(String name, boolean on) {
		return Component.literal(name + ": " + (on ? "ON" : "OFF"));
	}

	@Override
	protected void init() {
		SolarConfig c = SolarConfig.get();
		int cx = this.width / 2;
		int y = this.height / 2 - 62;
		this.addRenderableWidget(toggle(cx, y, "Solar HUD", c.hud, v -> c.hud = v));
		this.addRenderableWidget(toggle(cx, y + 24, "FPS", c.fps, v -> c.fps = v));
		this.addRenderableWidget(toggle(cx, y + 48, "Coordinates", c.coords, v -> c.coords = v));
		this.addRenderableWidget(toggle(cx, y + 72, "Ping", c.ping, v -> c.ping = v));
		this.addRenderableWidget(Button.builder(Component.literal("Reset positions"), b -> {
			c.offsets.clear();
			c.save();
		}).bounds(cx - 100, y + 100, 200, 20).build());
		this.addRenderableWidget(Button.builder(Component.literal("Done"), b -> this.onClose()).bounds(cx - 100, y + 124, 200, 20).build());
	}

	private Button toggle(int cx, int y, String name, boolean initial, java.util.function.Consumer<Boolean> set) {
		boolean[] state = {initial};
		return Button.builder(label(name, initial), b -> {
			state[0] = !state[0];
			set.accept(state[0]);
			b.setMessage(label(name, state[0]));
			SolarConfig.get().save();
		}).bounds(cx - 100, y, 200, 20).build();
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float a) {
		super.extractRenderState(g, mouseX, mouseY, a);
		g.centeredText(this.font, Component.literal("Mods").withStyle(SolarEditScreen.FONT), this.width / 2, this.height / 2 - 84, 0xFFFFFFFF);
	}

	@Override
	public void onClose() {
		SolarConfig.get().save();
		this.minecraft.gui.setScreen(this.parent);
	}
}
