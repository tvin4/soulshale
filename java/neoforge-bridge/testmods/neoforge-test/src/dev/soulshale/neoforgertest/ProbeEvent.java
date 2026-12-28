package dev.soulshale.neoforgertest;

import net.neoforged.bus.api.Event;
import net.neoforged.fml.event.IModBusEvent;

/** Prototype probe event; listeners append to {@link #value}. */
public final class ProbeEvent extends Event implements IModBusEvent {
  public String value;

  public ProbeEvent(String value) {
    this.value = value;
  }

  public String value() {
    return value;
  }
}
