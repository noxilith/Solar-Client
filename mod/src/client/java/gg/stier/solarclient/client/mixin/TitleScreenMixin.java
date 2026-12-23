package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.IconRow;
import gg.stier.solarclient.client.SolarEditScreen;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Adds a Solar Client button to the row of small icon buttons (friends, language, accessibility, and
 * whatever other mods add there). The row is laid out again every frame, so buttons that other mods
 * add later never overlap ours.
 */
@Mixin(value = TitleScreen.class, priority = 2000)
public abstract class TitleScreenMixin extends Screen {
	@Unique
	private SpriteIconButton solarclient$button;
	@Unique
	private int solarclient$rowY = -1;

	private TitleScreenMixin() {
		super(Component.empty());
	}

	@Inject(method = "init", at = @At("TAIL"))
	private void solarclient$addButton(CallbackInfo ci) {
		this.solarclient$button = null;
		this.solarclient$rowY = -1;
		for (GuiEventListener child : this.children()) {
			if (child instanceof SpriteIconButton b && b.getWidth() == 20 && b.getHeight() == 20) {
				this.solarclient$rowY = b.getY();
				break;
			}
		}
		if (this.solarclient$rowY < 0) return;

		SpriteIconButton solar = SpriteIconButton.builder(
						Component.literal("Solar Client"),
						button -> this.minecraft.gui.setScreen(new SolarEditScreen(this)),
						true)
				.size(20, 20)
				.sprite(Identifier.fromNamespaceAndPath("solarclient", "logo"), 14, 14)
				.tooltip(Component.literal("Solar Client"))
				.build();
		this.addRenderableWidget(solar);
		this.solarclient$button = solar;
		IconRow.register(this, solar, this.solarclient$rowY);
	}
}
