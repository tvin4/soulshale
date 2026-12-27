package dev.soulshale.fabricapitest;

import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.Event;
import net.fabricmc.fabric.api.event.EventFactory;
import net.minecraft.class_2168;
import net.minecraft.class_2960;

/**
 * A real Fabric mod built against the published Fabric API base module (0.116.19): it creates an
 * array-backed event, registers handlers on the default and a custom phase, orders the phases and
 * reports the invoker result through a bridge command. This exercises the first net.minecraft
 * intermediary class ({@code class_2960}) and the unmodified Fabric API base classes.
 */
public final class FabricApiTestMod implements ModInitializer {
  @FunctionalInterface
  public interface Transformer {
    String apply(String value);
  }

  private static final Event<Transformer> EVENT =
      EventFactory.createArrayBacked(
          Transformer.class,
          callbacks ->
              value -> {
                String current = value;
                for (Transformer callback : callbacks) {
                  current = callback.apply(current);
                }
                return current;
              });

  @Override
  public void onInitialize() {
    class_2960 phase = class_2960.method_60655("soulshale", "after_default");
    EVENT.addPhaseOrdering(Event.DEFAULT_PHASE, phase);
    EVENT.register(value -> value + "+" + Event.DEFAULT_PHASE.method_12836());
    EVENT.register(phase, value -> value + "+" + phase.method_12832());
    String result = EVENT.invoker().apply("event");
    Soulshale.registerCommand(
        "fabric-api-event",
        "Result of the published Fabric API base event pipeline",
        ctx -> CommandResult.reply("result=" + result));
    CommandRegistrationCallback.EVENT.register(
        (dispatcher, registryAccess, environment) ->
            dispatcher.register(
                LiteralArgumentBuilder.<class_2168>literal("fabric-api-command")
                    .executes(context -> 7)));
  }
}
