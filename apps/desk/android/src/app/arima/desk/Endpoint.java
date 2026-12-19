package app.arima.desk;
import java.net.URI;
import java.util.Locale;

public final class Endpoint {
    public static String base(String input) {
        URI uri=URI.create(input.trim());
        String host=uri.getHost();
        if (!"https".equalsIgnoreCase(uri.getScheme()) || host==null ||
              !host.toLowerCase(Locale.ROOT).matches("([a-z0-9-]+\\.){2,}ts\\.net") ||
              uri.getRawUserInfo()!=null || uri.getPort()!=-1 ||
              uri.getRawQuery()!=null || uri.getRawFragment()!=null ||
              !(uri.getRawPath().isEmpty() || "/".equals(uri.getRawPath())))
            throw new IllegalArgumentException("Use the private HTTPS address from Tailscale Serve.");
        return "https://"+host.toLowerCase(Locale.ROOT);
    }
    private Endpoint(){}
}
