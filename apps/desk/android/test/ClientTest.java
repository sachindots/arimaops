package app.arima.desk;
import java.io.*;
import java.net.*;
import java.security.cert.Certificate;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Test the production transport without DNS, a live account or third-party traffic. */
public final class ClientTest {
    static int code=200;
    static String response="{\"stale\":false}";
    static Fake connection;
    static class Fake extends HttpsURLConnection {
        ByteArrayOutputStream body=new ByteArrayOutputStream();
        boolean closed;
        Fake(URL u){super(u);}
        public void disconnect(){closed=true;}
        public boolean usingProxy(){return false;}
        public void connect(){}
        public String getCipherSuite(){return "mock";}
        public Certificate[] getLocalCertificates(){return null;}
        public Certificate[] getServerCertificates(){return null;}
        public OutputStream getOutputStream(){return body;}
        public int getResponseCode(){return code;}
        public InputStream getInputStream(){return new ByteArrayInputStream(response.getBytes(UTF_8));}
    }
    static void check(boolean condition){
        if(!condition)throw new AssertionError();
    }
    static void common(String suffix) {
        check(connection.closed&&!connection.getInstanceFollowRedirects()&&!connection.getUseCaches());
        check(connection.getURL().toString().equals("https://test.lab.ts.net"+suffix));
        check(connection.getConnectTimeout()==8000&&connection.getReadTimeout()==8000);
        check(connection.getRequestProperty("Authorization").equals("Basic ZG90OnNhbXBsZQ=="));
    }
    public static void main(String[] args) throws Exception {
        URL.setURLStreamHandlerFactory(scheme->{
            if(!scheme.equals("https")&&!scheme.equals("http"))return null;
            return new URLStreamHandler(){
                protected URLConnection openConnection(URL url){
                    check(url.getProtocol().equals("https"));
                    return connection=new Fake(url);
                }
            };
        });
        Client client=new Client("https://test.lab.ts.net","sample");
        check(client.request(null).toString().equals(response));
        common("/v1/board");
        check(connection.getRequestMethod().equals("GET")&&connection.body.size()==0);
        check(connection.getRequestProperty("X-Arima-Action")==null);
        String request="{\"ticket\":\"sample\",\"choice\":\"Approve\"}";
        response="{\"recorded\":true}";
        check(client.request(new JSONObject(request)).toString().equals(response));
        common("/v1/decision");
        check(connection.getRequestMethod().equals("POST"));
        check(connection.getRequestProperty("X-Arima-Action").equals("decision"));
        check(connection.getRequestProperty("Content-Type").equals("application/json"));
        check(connection.body.toString("UTF-8").equals(request));
        for(int status:new int[]{301,302,307,401,403,409,503}){
            code=status;
            try {client.request(null); throw new AssertionError();}
            catch(Client.Failure e){check(e.code==status&&connection.closed);}
        }
        code=200;
        response="x".repeat(524289);
        try{client.request(null);throw new AssertionError();}
        catch(IOException e){check(connection.closed);}
        System.out.println("PASS · Android transport, headers, decision body, redirects, errors, size limit and cleanup");
    }
}
