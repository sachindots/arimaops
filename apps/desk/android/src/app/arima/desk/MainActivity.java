package app.arima.desk;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.text.DateFormat;
import java.util.Date;
import java.util.concurrent.*;
import org.json.*;

public final class MainActivity extends Activity {
    private final Handler ui=new Handler(Looper.getMainLooper());
    private final ExecutorService network=Executors.newSingleThreadExecutor();
    private static final int INK=0xffeeeeee,MUTED=0xffababab,ACCENT=0xff61dced,WARN=0xfff7bb70;
    private Client client;
    private LinearLayout content,rows;
    private TextView state;
    private ScrollView scroll;
    private boolean visible,busy,confirming;
    private final Runnable refresh=()->load(null);

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        scroll=new ScrollView(this);
        scroll.setBackgroundColor(Color.BLACK);
        content=column();
        scroll.addView(content);
        scroll.setOnApplyWindowInsetsListener((v,i)->{
            v.setPadding(i.getSystemWindowInsetLeft(),i.getSystemWindowInsetTop(),i.getSystemWindowInsetRight(),i.getSystemWindowInsetBottom());
            return i;
        });
        setContentView(scroll);
        connectForm("");
    }
    private int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private LinearLayout column(){
        LinearLayout v=new LinearLayout(this);
        v.setOrientation(LinearLayout.VERTICAL);
        return v;
    }
    private LinearLayout row(LinearLayout parent){
        LinearLayout l=new LinearLayout(this);
        l.setGravity(Gravity.CENTER_VERTICAL);
        parent.addView(l);
        return l;
    }
    private TextView text(LinearLayout parent,String msg,int size,int color){
        TextView t=new TextView(this);
        t.setText(msg);
        t.setTextColor(color);
        t.setTextSize(size);
        t.setPadding(0,dp(7),0,dp(7));
        if(size>=19)t.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        parent.addView(t);
        return t;
    }
    private void line(LinearLayout parent){
        View v=new View(this);v.setBackgroundColor(0xff2b2b2b);
        LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(-1,dp(1));
        params.setMargins(0,dp(14),0,dp(14));parent.addView(v,params);
    }
    private void action(LinearLayout parent,String label,boolean primary,Runnable run){
        Button b=new Button(this);
        b.setText(label);b.setAllCaps(false);b.setTextSize(15);
        b.setBackgroundTintList(ColorStateList.valueOf(primary?INK:0xff1c1c1c));
        b.setTextColor(primary?Color.BLACK:INK);b.setMinHeight(dp(52));
        b.setOnClickListener(v->run.run());
        parent.addView(b);
    }
    private EditText field(String hint,int type){
        EditText e=new EditText(this);
        e.setHint(hint);e.setInputType(type);e.setSingleLine();
        e.setTextSize(16);e.setSaveEnabled(false);e.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        e.setMinHeight(dp(54));content.addView(e);return e;
    }
    private void header(){
        content.removeAllViews();content.setPadding(dp(22),dp(20),dp(22),dp(32));
        LinearLayout brand=row(content);
        ImageView lion=new ImageView(this);lion.setImageResource(R.drawable.lion);
        brand.addView(lion,dp(36),dp(36));
        text(brand,"  ArimaOps",19,INK);line(content);
    }
    private void connectForm(String message){
        ui.removeCallbacks(refresh);busy=false;confirming=false;
        client=null;header();
        text(content,"Connect to your desk",26,INK);
        text(content,"Use the private address from Tailscale Serve and the session password shown on your desktop.",15,MUTED);
        EditText url=field("https://desk.team.ts.net",InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        EditText pw=field("Session password",InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        TextView error=text(content,message,14,WARN);
        action(content,"Open mission board",true,()->{
            if(pw.length()<16){error.setText("Check the session password.");return;}
            try { client=new Client(url.getText().toString(),pw.getText().toString()); }
            catch(IllegalArgumentException e){error.setText("Enter your full HTTPS .ts.net address.");return;}
            pw.getText().clear();board();load(null);
        });
        text(content,"Session only. Disconnect to forget the password. Your desktop controls which decisions are shared.",14,MUTED);
    }
    private void board(){
        header();text(content,"Mission board",27,INK);
        state=text(content,"Connecting…",14,ACCENT);
        state.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        LinearLayout actions=row(content);
        action(actions,"Refresh",false,refresh);
        action(actions,"Disconnect",false,()->connectForm(""));
        rows=column();content.addView(rows);
    }
    private void showBoard(JSONObject board) throws JSONException {
        boolean stale=board.getBoolean("stale");
        String mode=board.getBoolean("decisions")?"Board decisions":"Read only";
        String time=DateFormat.getTimeInstance(DateFormat.SHORT).format(new Date());
        state.setText(stale?"Last known status · refresh on desktop":mode+"  ·  Updated "+time);
        state.setTextColor(stale?WARN:ACCENT);
        int offset=scroll.getScrollY();
        rows.removeAllViews();
        JSONArray list=board.getJSONArray("projects");
        for(int n=0;n<list.length();n++){
            JSONObject p=list.getJSONObject(n);
            line(rows);
            text(rows,p.getString("name"),20,INK);
            text(rows,p.getString("state"),15,p.has("ticket")?WARN:ACCENT);
            text(rows,p.getInt("running")+" running   ·   "+p.getInt("unread")+" unread   ·   "+p.getInt("changed")+" changed",14,MUTED);
            if(!stale&&p.has("ticket")){
                text(rows,p.getString("request"),16,INK);
                LinearLayout buttons=row(rows);
                action(buttons,"Approve",true,()->confirm(p,"Approve"));
                action(buttons,"Decline",false,()->confirm(p,"Decline"));
            }
        }
        if(list.length()==0)text(rows,"No projects attached.",16,MUTED);
        text(rows,"Updates every 15 seconds while open. A board decision never runs an agent or changes files.",13,MUTED);
        rows.post(()->scroll.scrollTo(0,offset));
    }
    private void confirm(JSONObject item,String choice){
        if(busy||confirming||!visible)return;
        confirming=true;ui.removeCallbacks(refresh);
        AlertDialog dialog=new AlertDialog.Builder(this)
            .setTitle(choice+" · "+item.optString("name")+"?")
            .setMessage(item.optString("request")+"\n\nRecord this decision on your desktop.")
            .setNegativeButton("Cancel",null).setPositiveButton("Record decision",(d,w)->{
                if(!visible)return;
                confirming=false;
                try{load(new JSONObject().put("ticket",item.getString("ticket")).put("choice",choice));}
                catch(JSONException e){load(null);}
            }).create();
        dialog.setOnDismissListener(d->{confirming=false;if(visible&&!busy)schedule();});
        dialog.show();
    }
    private void schedule(){ui.removeCallbacks(refresh);if(visible&&client!=null)ui.postDelayed(refresh,15000);}
    private void load(JSONObject data){
        if(!visible||busy||confirming||client==null)return;
        busy=true;ui.removeCallbacks(refresh);
        Client current=client;
        state.setText(data==null?"Refreshing…":"Recording decision…");
        network.execute(()->{
            try{
                JSONObject result=current.request(data);
                ui.post(()->{
                    if(current!=client)return;
                    busy=false;
                    if(data!=null){
                        if(!result.optBoolean("recorded")){failed("Check the desktop before retrying.");return;}
                        Toast.makeText(this,"Decision recorded",Toast.LENGTH_SHORT).show();
                        rows.removeAllViews();load(null);return;
                    }
                    try{showBoard(result);schedule();}catch(JSONException e){failed("Invalid response from desktop.");}
                });
            }catch(Exception e){
                int status=e instanceof Client.Failure?((Client.Failure)e).code:0;
                ui.post(()->{
                    if(current!=client)return;
                    if(status==401){connectForm("The desktop session expired or the password is incorrect.");return;}
                    if(status==409){failed("Decision expired. Refresh to check the project.");return;}
                    failed(data==null?"Connection unavailable. Check Tailscale and refresh.":"Outcome unknown. Refresh before taking action.");
                });
            }
        });
    }
    private void failed(String message){
        busy=false;state.setText(message);state.setTextColor(WARN);rows.removeAllViews();
    }
    @Override protected void onResume(){super.onResume();visible=true;if(client!=null)load(null);}
    @Override protected void onPause(){visible=false;ui.removeCallbacks(refresh);super.onPause();}
    @Override protected void onDestroy(){ui.removeCallbacksAndMessages(null);network.shutdownNow();client=null;super.onDestroy();}
}
