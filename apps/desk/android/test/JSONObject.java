// Host-JVM test double only. Android owns parsing and serialization in the installed app.
package org.json;
public final class JSONObject {
    private final String json;
    public JSONObject(String json) { this.json=json; }
    public String toString() { return json; }
}
