import app.arima.desk.Endpoint;
public class EndpointTest {
    public static void main(String[] args) {
        if(!Endpoint.base(" https://Desk.team.ts.net/ ").equals("https://desk.team.ts.net"))throw new AssertionError();
        for(String value:new String[]{"http://desk.team.ts.net","https://desk.team.ts.net.evil.invalid",
          "https://user@desk.team.ts.net","https://desk.team.ts.net:444","https://desk.team.ts.net?abc",
          "https://desk.team.ts.net/a","https://127.0.0.1","https://desk.team.ts.net/#extra","desk.team.ts.net"}){
            try{ Endpoint.base(value);throw new AssertionError(value); }catch(IllegalArgumentException expected){}
        }
        System.out.println("PASS · Android address validation");
    }
}
