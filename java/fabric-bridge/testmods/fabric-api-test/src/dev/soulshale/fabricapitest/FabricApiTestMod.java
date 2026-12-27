package dev.soulshale.fabricapitest;

import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.Event;
import net.fabricmc.fabric.api.event.EventFactory;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerWorldEvents;
import net.minecraft.class_2170;
import net.minecraft.class_2960;

/**
 * A real Fabric mod built against the published Fabric API modules (0.116.19): it creates an
 * array-backed event, registers handlers on the default and a custom phase, orders the phases and
 * reports the invoker result through a bridge command. It also listens to the published Fabric API
 * lifecycle and tick events (whose mixins target the bridge's intermediary {@code net.minecraft}
 * classes) and reports what it observed.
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

  private static final List<String> LIFECYCLE = new CopyOnWriteArrayList<>();
  private static final AtomicInteger TICK_STARTS = new AtomicInteger();
  private static final AtomicInteger TICK_ENDS = new AtomicInteger();
  private static final AtomicInteger WORLD_TICK_STARTS = new AtomicInteger();
  private static final AtomicInteger WORLD_TICK_ENDS = new AtomicInteger();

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
            dispatcher.register(class_2170.method_9247("fabric-api-command").executes(context -> 7)));
    // The legacy v1 command API (deprecated, 0 mixins) dispatches through the v2 callback above.
    net.fabricmc.fabric.api.command.v1.CommandRegistrationCallback.EVENT.register(
        (dispatcher, dedicated) ->
            dispatcher.register(
                class_2170
                    .method_9247("fabric-api-legacy-command")
                    .executes(context -> dedicated ? 11 : 9)));

    ServerLifecycleEvents.SERVER_STARTING.register(server -> LIFECYCLE.add("starting"));
    ServerLifecycleEvents.SERVER_STARTED.register(server -> LIFECYCLE.add("started"));
    ServerLifecycleEvents.SERVER_STOPPING.register(server -> LIFECYCLE.add("stopping"));
    ServerLifecycleEvents.SERVER_STOPPED.register(server -> LIFECYCLE.add("stopped"));
    ServerWorldEvents.LOAD.register((server, world) -> LIFECYCLE.add("world_load"));
    ServerWorldEvents.UNLOAD.register((server, world) -> LIFECYCLE.add("world_unload"));
    ServerTickEvents.START_SERVER_TICK.register(server -> TICK_STARTS.incrementAndGet());
    ServerTickEvents.END_SERVER_TICK.register(server -> TICK_ENDS.incrementAndGet());
    ServerTickEvents.START_WORLD_TICK.register(world -> WORLD_TICK_STARTS.incrementAndGet());
    ServerTickEvents.END_WORLD_TICK.register(world -> WORLD_TICK_ENDS.incrementAndGet());
    Soulshale.registerCommand(
        "fabric-api-lifecycle",
        "Lifecycle and tick events observed from the published Fabric API",
        ctx ->
            CommandResult.reply(
                "events="
                    + String.join(",", LIFECYCLE)
                    + " ticks="
                    + TICK_STARTS.get()
                    + "/"
                    + TICK_ENDS.get()
                    + " world_ticks="
                    + WORLD_TICK_STARTS.get()
                    + "/"
                    + WORLD_TICK_ENDS.get()));
  }
}
