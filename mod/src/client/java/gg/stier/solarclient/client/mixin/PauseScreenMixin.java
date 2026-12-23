package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.IconRow;
import gg.stier.solarclient.client.SolarEditScreen;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Adds the Solar Client button to the pause menu's row of icon buttons (next to friends). */
@Mixin(value = PauseScreen.class, priority = 2000)
public abstract class PauseScreenMixin extends Screen {
	private PauseScreenMixin() {
		super(Component.empty());
	}

	@Inject(method = "init", at = @At("TAIL"))
	private void solarclient$addButton(CallbackInfo ci) {
		int rowY = -1;
		for (GuiEventListener child : this.children()) {
			if (child instanceof SpriteIconButton b && b.getWidth() == 20 && b.getHeight() == 20) {
				rowY = b.getY();
				break;
			}
		}
		if (rowY < 0) return;
		SpriteIconButton solar = SpriteIconButton.builder(
						Component.literal("Solar Client"),
						button -> this.minecraft.gui.setScreen(new SolarEditScreen(this)),
						true)
				.width(20)
				.sprite(Identifier.fromNamespaceAndPath("solarclient", "logo"), 15, 15)
				.tooltip(Component.literal("Solar Client"))
				.build();
		this.addRenderableWidget(solar);
		IconRow.register(this, solar, rowY);
	}
}
