package app.arima.desk;

import java.net.URL;
import java.io.*;
import java.util.Base64;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;
import static java.nio.charset.StandardCharsets.UTF_8;

final class Client {
    final String base;
    private final String auth;
    static final class Failure extends IOException {
        final int code;
        Failure(int value){code=value;}
    }
    Client(String target,String password){
        base=Endpoint.base(target);
        auth="Basic "+Base64.getEncoder().encodeToString(("dot:"+password).getBytes(UTF_8));
    }
    JSONObject request(JSONObject decision) throws Exception {
        HttpsURLConnection c=(HttpsURLConnection)new URL(base+(decision==null?"/v1/board":"/v1/decision")).openConnection();
        try{
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setInstanceFollowRedirects(false);
            c.setUseCaches(false);
            c.setRequestProperty("Authorization",auth);
            if(decision!=null){
                byte[] bytes=decision.toString().getBytes(UTF_8);
                c.setRequestProperty("X-Arima-Action","decision");
                c.setRequestProperty("Content-Type","application/json");
                c.setRequestMethod("POST");
                c.setDoOutput(true);
                c.setFixedLengthStreamingMode(bytes.length);
                try(OutputStream out=c.getOutputStream()){out.write(bytes);}
            }
            int status=c.getResponseCode();
            if(status!=200)throw new Failure(status);
            try(InputStream in=c.getInputStream();ByteArrayOutputStream buf=new ByteArrayOutputStream()){
                byte[] bytes=new byte[4096];int count;
                while((count=in.read(bytes))!=-1){
                    if(buf.size()+count>524288)throw new IOException();
                    buf.write(bytes,0,count);
                }
                return new JSONObject(buf.toString("UTF-8"));
            }
        }finally{c.disconnect();}
    }
}
